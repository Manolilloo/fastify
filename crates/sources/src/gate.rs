//! Ritmo de peticiones a YouTube. El 27-12-2026, unas 300 búsquedas en ocho minutos bastaron para que Google
//! bloqueara la conexión; el 28, unas 120 en un minuto. Aquí se espacian y, si aun así llega el bloqueo, se deja de insistir un rato.

use mp_core::{ErrorKind, SourceError};
use std::{
    collections::VecDeque,
    sync::Mutex,
    time::{Duration, Instant},
};

/// Quién pide: lo que hace el usuario pasa enseguida; lo de fondo, despacio.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pace {
    Interactive,
    Background,
    /// Una lista que se está trayendo: deprisa mientras no se haya pedido mucho, y después como lo de fondo.
    Batch,
}

/// Lo que se recuerda para no pasarse, y lo que cabe en ello yendo deprisa: la tercera parte de lo que hizo saltar el bloqueo.
const WINDOW: Duration = Duration::from_secs(8 * 60);
const QUICK: usize = 100;

pub struct Gate {
    state: Mutex<State>,
    interactive: Duration,
    background: Duration,
    batch: Duration,
    /// Primera pausa tras un bloqueo; se dobla cada vez que se repite.
    penalty: Duration,
}

#[derive(Default)]
struct State {
    next: Option<Instant>,
    blocked_until: Option<Instant>,
    strikes: u32,
    /// Cuándo se ha pedido cada cosa, de quien sea.
    past: VecDeque<Instant>,
    /// Turno de la próxima de una lista.
    batch: Option<Instant>,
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
        // Una lista de cien, unos dos minutos y medio. Con dos por segundo YouTube bloquea antes de acabarla.
        let batch = if background.is_zero() { background } else { Duration::from_millis(1500).min(background) };
        Self { state: Mutex::default(), interactive, background, batch, penalty }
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
            while s.past.front().is_some_and(|p| now.duration_since(*p) > WINDOW) {
                s.past.pop_front();
            }
            let many = s.past.len() >= QUICK;
            s.past.push_back(now);
            if pace == Pace::Batch {
                // Varias a la vez, cada una con su turno, y sin tocar el de lo que pide el usuario.
                let at = s.batch.map_or(now, |n| n.max(now));
                s.batch = Some(at + if many { self.background } else { self.batch });
                at - now
            } else {
                let gap = if pace == Pace::Interactive { self.interactive } else { self.background };
                // Lo de fondo no reserva turno por delante: así nunca hace esperar a lo que pide el usuario.
                let at = s.next.map_or(now, |n| n.max(now));
                s.next = Some(at + self.interactive);
                at - now + gap.saturating_sub(self.interactive)
            }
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
    fn a_list_goes_fast_until_it_has_asked_a_lot() {
        let g = Gate::new(Duration::ZERO, Duration::from_millis(40), Duration::from_secs(1));
        g.state.lock().unwrap().past.extend(std::iter::repeat_n(Instant::now(), QUICK - 1));
        let turn = || g.state.lock().unwrap().batch.unwrap();
        // La batida deprisa no puede ser más lenta que la de fondo; aquí se mide solo cuál se usa.
        let g2 = Gate { batch: Duration::from_millis(1), ..Gate::new(Duration::ZERO, Duration::from_millis(40), Duration::ZERO) };
        let t = Instant::now();
        (0..10).for_each(|_| g2.enter(Pace::Batch).unwrap());
        assert!(t.elapsed() < Duration::from_millis(100));
        g.enter(Pace::Batch).unwrap();
        let first = turn();
        g.enter(Pace::Batch).unwrap();
        assert!(turn() - first >= Duration::from_millis(40), "pasado el cupo, despacio");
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
