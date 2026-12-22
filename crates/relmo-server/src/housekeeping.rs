//! Work that nobody asks for: deleting old files and noticing new ones.

use std::sync::Arc;
use std::time::Duration;

use tokio::time::interval;

use crate::server::Server;

const PAUSE: Duration = Duration::from_secs(60 * 60);

pub async fn run(server: Arc<Server>) {
    let mut hours = interval(PAUSE);
    loop {
        hours.tick().await;
        server.drafts.remove_old();
        server.submissions.remove_old();
        server.catalogues.read_changes();
    }
}
