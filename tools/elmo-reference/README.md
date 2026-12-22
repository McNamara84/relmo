# Reference files from ELMO

`generate.php` lets the real ELMO save our example datasets and write its XML and JSON-LD downloads. The tests in `crates/relmo-core/tests/elmo` compare RELMO with these files. You only need this tool to add a dataset or to move to a newer ELMO.

| Folder in `crates/relmo-core/tests/elmo` | Content |
| --- | --- |
| `inputs` | the datasets in RELMO's own format |
| `expected` | the files of ELMO, unchanged |
| `deviations` | what RELMO does differently, line by line |
| `published` | published metadata from ELMO's own tests, only for loading |

## Prepare

You need PHP 8.3 or newer with the extensions `mysqli`, `dom` and `xsl`, and a MariaDB or MySQL server.

1. Copy ELMO to a directory of its own. The script writes into its cache, so do not use a checkout that you work with. The current files come from the branch `dev`, commit 64dc6cb.

   ```sh
   git clone --branch dev https://github.com/McNamara84/elmo /tmp/elmo-ref
   ```

2. Create a database with the name `elmo_reference`. **The script deletes its tables before every dataset** and therefore accepts no other name.

   ```sql
   CREATE DATABASE elmo_reference;
   CREATE USER elmo IDENTIFIED BY 'elmo';
   GRANT ALL ON elmo_reference.* TO elmo;
   ```

## Run

```sh
cd crates/relmo-core/tests/elmo
DB_HOST=127.0.0.1 DB_USER=elmo DB_PASSWORD=elmo DB_NAME=elmo_reference \
  php ../../../../tools/elmo-reference/generate.php /tmp/elmo-ref inputs expected
```

Names of datasets at the end limit the run to these, for example `expected funding keywords`. Set `DB_PORT` if the server does not use 3306, and `ELMO_LOG` to a file to see the messages of ELMO.

Then compare:

```sh
cargo test --package relmo-core --test elmo
UPDATE_DEVIATIONS=1 cargo test --package relmo-core --test elmo    # accepts the current differences
```

Before you accept a difference, make sure that it is intended and that [docs/deviations-from-elmo.md](../../docs/deviations-from-elmo.md) explains it.
