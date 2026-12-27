//! Nothing goes out for now. After a backup is restored, what may already have gone out is held first; until that has
//! worked, the app opens but the worker waits and every once-only action (`effects::claim_in`) and charge is refused.
use std::sync::LazyLock;
use tokio::sync::watch;

pub const SAYS: &str = "Nothing is being sent yet: we couldn't check what already went out. Press Try again at the top.";

static ON: LazyLock<watch::Sender<bool>> = LazyLock::new(|| watch::Sender::new(false));

pub fn on() -> bool {
    *ON.borrow()
}
pub fn set(on: bool) {
    ON.send_replace(on);
}
/// Returns once things may go out.
pub async fn lifted() {
    let mut rx = ON.subscribe();
    let _ = rx.wait_for(|on| !on).await;
}
/// The refusal, for whatever sends or buys.
pub fn check() -> Result<(), sqlx::Error> {
    if on() {
        return Err(sqlx::Error::Protocol(SAYS.into()));
    }
    Ok(())
}
