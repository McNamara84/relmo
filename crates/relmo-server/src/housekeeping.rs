//! Work that nobody asks for: deleting old files and noticing new ones.

use std::sync::Arc;
use std::time::Duration;

use tokio::time::interval;

use crate::server::Server;

const HOUR: Duration = Duration::from_secs(60 * 60);
/// Where several instances share their lists, only one fetches the organisations. The others
/// find none until they notice the file. Looking only reads the time of its last change.
const MINUTE: Duration = Duration::from_secs(60);

pub async fn run(server: Arc<Server>) {
    let (mut hours, mut minutes) = (interval(HOUR), interval(MINUTE));
    loop {
        tokio::select! {
            _ = hours.tick() => {
                server.drafts.remove_old();
                server.submissions.remove_old();
            }
            _ = minutes.tick() => server.catalogues.read_changes(),
        }
    }
}
