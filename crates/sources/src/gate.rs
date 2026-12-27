//! Ritmo de peticiones a YouTube. El 27-12-2026, unas 300 búsquedas en ocho minutos bastaron para que Google
//! bloqueara la conexión. Aquí se espacian y, si aun así llega el bloqueo, se deja de insistir un rato.

use mp_core::{ErrorKind, SourceError};
use std::{
    sync::Mutex,
    time::{Duration, Instant},
};

/// Quién pide: lo que hace el usuario pasa enseguida; lo de fondo, despacio.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pace {
    Interactive,
    Background,
}

pub struct Gate {
    state: Mutex<State>,
    interactive: Duration,
    background: Duration,
    /// Primera pausa tras un bloqueo; se dobla cada vez que se repite.
    penalty: Duration,
}

#[derive(Default)]
struct State {
    next: Option<Instant>,
    blocked_until: Option<Instant>,
    strikes: u32,
}

/// Medido el 27-12-2026: unas 300 búsquedas en 8 minutos hicieron que Google bloqueara la conexión.
/// De fondo se va a menos de la mitad de ese ritmo.
impl Default for Gate {
    fn default() -> Self {
        Self::new(Duration::from_millis(300), Duration::from_secs(4), Duration::from_secs(300))
    }
}

impl Gate {
    pub fn new(interactive: Duration, background: Duration, penalty: Duration) -> Self {
        Self { state: Mutex::default(), interactive, background, penalty }
    }

    /// Sin esperas, para las pruebas.
    pub fn open() -> Self {
        Self::new(Duration::ZERO, Duration::ZERO, Duration::from_secs(300))
    }

    /// Espera su turno, o falla al momento si estamos bloqueados.
    pub fn enter(&self, pace: Pace) -> Result<(), SourceError> {
        let wait = {
            let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
            let now = Instant::now();
            if let Some(left) = s.blocked_until.and_then(|b| b.checked_duration_since(now)) {
                return Err(blocked(left));
            }
            let gap = if pace == Pace::Interactive { self.interactive } else { self.background };
            // Lo de fondo no reserva turno por delante: así nunca hace esperar a lo que pide el usuario.
            let at = s.next.map_or(now, |n| n.max(now));
            s.next = Some(at + self.interactive);
            at - now + gap.saturating_sub(self.interactive)
        };
        std::thread::sleep(wait);
        Ok(())
    }

    /// Apunta cómo ha ido la petición.
    pub fn report<T>(&self, r: &Result<T, SourceError>) {
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        match r {
            Err(e) if e.kind == ErrorKind::RateLimited => {
                let pause = self.penalty * 2u32.pow(s.strikes.min(4));
                s.strikes += 1;
                s.blocked_until = Some(Instant::now() + pause);
            }
            Ok(_) => s.strikes = 0,
            Err(_) => {}
        }
    }

    /// Cuánto falta para volver a intentarlo.
    pub fn blocked_for(&self) -> Option<Duration> {
        let s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        s.blocked_until.and_then(|b| b.checked_duration_since(Instant::now())).filter(|d| !d.is_zero())
    }
}

fn blocked(left: Duration) -> SourceError {
    let min = left.as_secs().div_ceil(60);
    SourceError::new(ErrorKind::RateLimited, format!("YouTube nos ha pedido parar; se vuelve a probar en {min} min"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stops_after_a_block_and_grows() {
        let g = Gate::new(Duration::ZERO, Duration::ZERO, Duration::from_millis(40));
        let fail: Result<(), _> = Err(SourceError::new(ErrorKind::RateLimited, "x"));
        assert!(g.enter(Pace::Interactive).is_ok());
        g.report(&fail);
        assert_eq!(g.enter(Pace::Interactive).unwrap_err().kind, ErrorKind::RateLimited);
        std::thread::sleep(Duration::from_millis(50));
        assert!(g.enter(Pace::Interactive).is_ok());
        g.report(&fail);
        assert!(g.blocked_for().unwrap() > Duration::from_millis(60), "la segunda pausa es más larga");
        std::thread::sleep(Duration::from_millis(90));
        g.report(&Ok(()));
        g.report(&fail);
        assert!(g.blocked_for().unwrap() <= Duration::from_millis(40), "un acierto borra la cuenta");
    }

    #[test]
    fn background_goes_slower_without_delaying_the_user() {
        let g = Gate::new(Duration::from_millis(10), Duration::from_millis(120), Duration::from_secs(1));
        std::thread::scope(|s| {
            s.spawn(|| {
                let t = Instant::now();
                g.enter(Pace::Background).unwrap();
                assert!(t.elapsed() >= Duration::from_millis(100));
            });
            std::thread::sleep(Duration::from_millis(20));
            let t = Instant::now();
            g.enter(Pace::Interactive).unwrap();
            assert!(t.elapsed() < Duration::from_millis(60));
        });
    }
}
