# Stage

RELMO runs next to ELMO on Stage. As with ELMO, GitHub builds the image and Portainer starts it, one container for each edition:

| Edition | Address | Volume |
| --- | --- | --- |
| Standard | <https://env.rz-vm182.gfz.de/relmo/> | `relmo_storage` |
| MSL | <https://env.rz-vm182.gfz.de/relmo-msl/> | `relmo_msl_storage` |
| IGSN | <https://env.rz-vm182.gfz.de/relmo-igsn/> | `relmo_igsn_storage` |

1. Somebody merges into `main`.
2. CI runs all tests, scans the image for vulnerabilities and publishes exactly this image as `ghcr.io/mcnamara84/relmo`.
3. CI writes `docker-compose.stage.yml` with the digest of the image to the branch `deploy/stage` (`scripts/deploy-stage.sh`). The branch contains nothing else. Nobody should change it by hand.
4. Portainer looks at the branch every few minutes and restarts RELMO if there is something new.

If a test fails, Stage stays as it is. The edition GEM follows as a further service in the same file.

## Setting it up in Portainer

This is needed once, after the first merge that has created the branch `deploy/stage`.

1. **Stacks → Add stack**, name `relmo`, then **Repository**:

   | Field | Value |
   | --- | --- |
   | Repository URL | `https://github.com/McNamara84/relmo` |
   | Repository reference | `refs/heads/deploy/stage` |
   | Compose path | `docker-compose.stage.yml` |
   | GitOps updates | on, polling, every 5 minutes |

2. **Environment variables**: take over those of ELMO's stack, the names are the same. RELMO needs no `DB_…` and no `ROOT_PASSWORD`.

   | Variable | |
   | --- | --- |
   | `ERNIE_URL`, `ERNIE_API_KEY`, `XML_SUBMIT_ADDRESS` | needed, the stack does not start without them |
   | `ELMO_API_KEY`, `GOOGLE_MAPS_API_KEY`, `GOOGLE_MAPS_MAP_ID`, `FEEDBACK_ADDRESS`, `CONTACT_ADDRESS_REPOSITORY`, `DATACITE_JSONLD_CONTEXT_URL`, `FUNDER_PID` | as for ELMO |
   | `SMTP_HOST`, `SMTP_PORT`, `SMTP_SECURE`, `SMTP_AUTH`, `SMTP_USER`, `SMTP_PASSWORD`, `SMTP_SENDER` | as for ELMO, only used if mails are switched on |
   | `XML_SUBMIT_ADDRESS_MSL` | as for ELMO, the curators for MSL. If empty, `XML_SUBMIT_ADDRESS` applies. |
   | `TIMEZONE_API_KEY` | new and optional, updates the list of time zones |
   | `SIMULATE_EMAIL` | see below |

3. **Deploy the stack.** The containers are "healthy" after a few seconds. In the first minutes, `relmo` downloads the lists of organisations and funders for all editions, so it needs access to Zenodo and Crossref. The log says if that fails.

You do not have to be an administrator of Portainer for this. If an ordinary user deploys the stack, Portainer refuses several settings, among them `security_opt`, `cap_drop`, `privileged`, `devices`, `sysctls` and folders of the host as volumes. The file must therefore do without them.

The stack uses the network `traefik`, which already exists for ELMO. If Portainer answers `network "traefik": forbidden to join this network`, an administrator has to open that network under **Networks → traefik → Access control** for you. If Portainer may not pull the image, the package is not public: GitHub → Packages → `relmo` → Package settings → Change visibility.

The key for Google Maps has to allow the addresses `https://env.rz-vm182.gfz.de/relmo/*` and `https://env.rz-vm182.gfz.de/relmo-msl/*`. The edition for IGSN only shows a map if a file contains a coverage.

### Mails

On Stage, RELMO only pretends to send mails, so that no test ends up with the curators. The log then says that there would have been a mail, and the submission is in the volume of the edition. To send real mails, set `XML_SUBMIT_ADDRESS`, `XML_SUBMIT_ADDRESS_MSL` and `FEEDBACK_ADDRESS` to a test address first, and then `SIMULATE_EMAIL` to `false`. The confirmation goes to the contact persons of the dataset, so use your own address there.

## Trying it out

- <https://env.rz-vm182.gfz.de/relmo/api/v2/general/alive> answers.
- The lists for resource types and licenses come from ERNIE, organisations are suggested for affiliations.
- The map appears and can be switched to the satellite view.
- A dataset can be submitted from the first field to the confirmation.
- MSL offers the laboratories of ERNIE, grouped by domain, and only its own resource types.

## Going back

Every commit on `deploy/stage` names the image of an earlier state. To return to it, set the variable `RELMO_STAGE_IMAGE` to that image, for example `ghcr.io/mcnamara84/relmo@sha256:…`, and update the stack. As long as the variable is set, new versions have no effect.

Drafts, submissions and keywords are in the volume of the edition, see [The server and its files](server.md). They survive updates, but not the deletion of the volume.
