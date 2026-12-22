<?php

/**
 * Writes the files that ELMO produces for our example datasets.
 *
 * Usage: php generate.php <elmo directory> <inputs directory> <expected directory> [case ...]
 *
 * The script fills ELMO's form fields from a RELMO dataset, saves them with ELMO's
 * own code and stores the XML and JSON-LD downloads unchanged. README.md tells how
 * to prepare ELMO and its database.
 */

declare(strict_types=1);

[, $elmo, $inputs, $expected] = $argv + [null, null, null, null];
if ($expected === null) {
    fwrite(STDERR, "Usage: php generate.php <elmo directory> <inputs directory> <expected directory> [case ...]\n");
    exit(2);
}
$cases = array_slice($argv, 4);

ini_set('error_log', getenv('ELMO_LOG') ?: '/dev/null');
error_reporting(E_ALL & ~E_DEPRECATED);
$_SERVER += ['REQUEST_METHOD' => 'POST', 'HTTP_HOST' => 'localhost', 'SCRIPT_NAME' => '/index.php'];

require $elmo . '/feature_flags.php';
require $elmo . '/includes/env_variables_reader.php';
$showMslMode = true;
require $elmo . '/includes/connect_db.php';
require $elmo . '/includes/save_to_db_helper.php';
if (getenv('DB_NAME') !== 'elmo_reference') {
    fwrite(STDERR, "This script empties the database, so its name has to be elmo_reference.\n");
    exit(2);
}
$connection = getConnection();
$connection->set_charset('utf8mb4');
define('INCLUDED_FROM_TEST', true);
require $elmo . '/scripts/install.php';

// ELMO notes in the ISO export when a thesaurus was last updated. It reads that from
// the copies that it keeps of ERNIE's data.
foreach (['gcmd_science_keywords', 'gcmd_platforms', 'gcmd_instruments', 'chronostrat_timescale', 'gemet'] as $name) {
    $copy = "$elmo/storage/cache/ernie_$name.json";
    if (!file_exists($copy)) {
        file_put_contents($copy, '{"lastUpdated": "2026-03-01"}');
    }
}

/** Finds the number that ELMO's form sends for an entry of a drop-down list. */
function lookup(mysqli $connection, string $table, string $id, string $column, string $value): string
{
    if ($value === '') {
        return '';
    }
    $statement = $connection->prepare("SELECT $id FROM $table WHERE REPLACE($column, ' ', '') = ?");
    $statement->bind_param('s', $value);
    $statement->execute();
    $row = $statement->get_result()->fetch_row();
    if ($row === null) {
        throw new RuntimeException("$table has no entry '$value'");
    }
    return (string) $row[0];
}

/** "DataCollector" becomes "Data Collector", the name in ELMO's list of roles. */
function role_name(string $type): string
{
    return preg_replace('/(?<=[a-z])(?=[A-Z])/', ' ', $type);
}

function affiliations(array $party): array
{
    return array_map(
        static fn (array $entry): array => ['label' => $entry['name'] ?? '', 'rorId' => $entry['ror'] ?? ''],
        $party['affiliations'] ?? []
    );
}

function party(array $entry): array
{
    if ($entry['type'] === 'institution') {
        $party = ['type' => 'institution', 'institutionname' => $entry['name'] ?? ''];
    } else {
        $party = [
            'type' => 'person',
            'familyname' => $entry['lastName'] ?? '',
            'givenname' => $entry['firstName'] ?? '',
            'orcid' => $entry['orcid'] ?? '',
        ];
    }
    return $party + [
        'email' => $entry['email'] ?? '',
        'website' => $entry['website'] ?? '',
        'affiliations' => affiliations($entry),
    ];
}

/** Builds the fields that the browser sends when someone saves this dataset in ELMO. */
function form_fields(mysqli $connection, array $dataset): array
{
    $json = static fn (array $value): string => json_encode($value, JSON_THROW_ON_ERROR | JSON_UNESCAPED_UNICODE);
    $column = static fn (array $rows, string $key): array => array_map(
        static fn (array $row): string => $row[$key] ?? '',
        $rows
    );

    $fields = [
        'resourceInformationPayload' => $json([
            'doi' => $dataset['doi'] ?? '',
            'year' => $dataset['year'] ?? '',
            'resourceTypeId' => lookup(
                $connection,
                'Resource_Type',
                'resource_name_id',
                'resource_type_general',
                $dataset['resourceType'] ?? ''
            ),
            'version' => $dataset['version'] ?? '',
            'languageId' => lookup($connection, 'Language', 'language_id', 'code', $dataset['language'] ?? ''),
            'titles' => array_map(static fn (array $title): array => [
                'text' => $title['text'],
                'typeId' => lookup($connection, 'Title_Type', 'title_type_id', 'name', $title['type']),
            ], $dataset['titles'] ?? []),
        ]),
        'dateCreated' => $dataset['dateCreated'] ?? '',
        'dateEmbargo' => $dataset['embargoUntil'] ?? '',
        'authorsPayload' => $json(array_map(
            static fn (array $author): array => party($author) + ['isContact' => $author['isContact'] ?? false],
            $dataset['authors'] ?? []
        )),
        'contributorsPayload' => $json(array_map(
            static fn (array $entry): array => party($entry) + ['roles' => array_map('role_name', $entry['roles'] ?? [])],
            $dataset['contributors'] ?? []
        )),
        'freekeywords' => [$json(array_map(
            static fn (string $keyword): array => ['value' => $keyword],
            $dataset['freeKeywords'] ?? []
        ))],
        'usedInstrumentsActive' => '1',
        'instrumentPid' => $column($dataset['instruments'] ?? [], 'pid'),
        'instrumentPidType' => $column($dataset['instruments'] ?? [], 'pidType'),
        'relatedWorksPayload' => $json(array_map(static fn (array $work, int $index): array => [
            'entryKey' => "entry-$index",
            'identifier' => $work['identifier'] ?? '',
            'relation' => $work['relation'] ?? '',
            'relationId' => lookup($connection, 'Relation', 'relation_id', 'name', $work['relation'] ?? ''),
            'identifierType' => $work['identifierType'] ?? '',
        ], $dataset['relatedWorks'] ?? [], array_keys($dataset['relatedWorks'] ?? []))),
        'laboratoryName' => $column($dataset['laboratories'] ?? [], 'name'),
        'LabId' => $column($dataset['laboratories'] ?? [], 'id'),
        'laboratoryAffiliation' => $column($dataset['laboratories'] ?? [], 'affiliation'),
        'laboratoryRorIds' => $column($dataset['laboratories'] ?? [], 'ror'),
    ];

    if (isset($dataset['license'])) {
        $license = $dataset['license'];
        $fields['licensePayload'] = $json(['version' => 1, 'license' => [
            'identifier' => $license['identifier'] ?? null,
            'name' => $license['name'] ?? '',
            'uri' => $license['uri'] ?? null,
            'scheme_uri' => $license['schemeUri'] ?? null,
            'scheme_name' => $license['scheme'] ?? null,
        ]]);
    }

    foreach ($dataset['descriptions'] ?? [] as $description) {
        if ($description['type'] === 'Abstract') {
            $fields['descriptionAbstract'] = $description['text'];
        } else {
            $fields['description'][$description['type']] = $description['text'];
        }
    }

    $thesauri = [
        'science' => 'gcmdScienceKeywords',
        'msl' => 'MSLKeywords',
        'platforms' => 'platforms',
        'instruments' => 'instruments',
        'chronostratigraphy' => 'chronostratKeywords',
        'gemet' => 'gemetKeywords',
    ];
    foreach ($thesauri as $thesaurus => $field) {
        $keywords = array_values(array_filter(
            $dataset['keywords'] ?? [],
            static fn (array $keyword): bool => $keyword['thesaurus'] === $thesaurus
        ));
        $fields[$field] = $keywords === [] ? '' : $json(array_map(static fn (array $keyword): array => [
            'value' => $keyword['text'],
            'id' => $keyword['id'] ?? '',
            'scheme' => $keyword['scheme'] ?? '',
            'schemeURI' => $keyword['schemeUri'] ?? '',
            'language' => $keyword['language'] ?? '',
        ], $keywords));
    }

    $coverages = $dataset['coverages'] ?? [];
    foreach ([
        'tscLatitudeMin' => 'latMin',
        'tscLatitudeMax' => 'latMax',
        'tscLongitudeMin' => 'lngMin',
        'tscLongitudeMax' => 'lngMax',
        'tscDescription' => 'description',
        'tscDateStart' => 'dateStart',
        'tscTimeStart' => 'timeStart',
        'tscDateEnd' => 'dateEnd',
        'tscTimeEnd' => 'timeEnd',
        'tscTimezone' => 'timezone',
    ] as $field => $key) {
        $fields[$field] = $column($coverages, $key);
    }

    foreach ([
        'funder' => 'funder',
        'funderId' => 'funderId',
        'funderidtyp' => 'funderIdType',
        'grantNummer' => 'awardNumber',
        'grantName' => 'awardTitle',
        'awardURI' => 'awardUri',
    ] as $field => $key) {
        $fields[$field] = $column($dataset['funding'] ?? [], $key);
    }

    return $fields;
}

$files = $cases === []
    ? glob($inputs . '/*.json')
    : array_map(static fn (string $case): string => "$inputs/$case.json", $cases);
foreach ($files as $file) {
    $case = basename($file, '.json');
    $dataset = json_decode(file_get_contents($file), true, 512, JSON_THROW_ON_ERROR);
    // Entries of earlier datasets would change the order and the spelling of keywords.
    dropTables($connection);
    createDatabaseStructure($connection);
    insertLookupData($connection);

    $fields = form_fields($connection, $dataset);
    $id = saveALL($fields);
    foreach (['xml', 'jsonld'] as $format) {
        // ELMO's mapping changes the data it gets, so each download starts from the form again.
        $download = generateDatasetPayloadByResourceId($id, ['format' => $format, 'postData' => $fields]);
        file_put_contents("$expected/$case.{$download['extension']}", rtrim($download['payload']) . "\n");
    }
    echo "$case\n";
}
