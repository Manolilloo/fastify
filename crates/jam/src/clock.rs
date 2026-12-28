//! La hora del servicio, calculada desde aquí: el reloj de cada PC va a su aire.

use std::collections::VecDeque;

const KEPT: usize = 8;

#[derive(Default)]
pub struct Sync {
    /// Ida y vuelta, y cuánto va por delante el servicio.
    seen: VecDeque<(f64, f64)>,
    offset: f64,
}

impl Sync {
    /// Sin haber preguntado aún: vale para empezar.
    pub fn guess(&mut self, server: f64, now: f64) {
        self.seen.clear();
        self.offset = server - now;
    }
    /// Una respuesta: pedida en `sent`, contestada a la hora `server` y recibida en `now`. Dice si ha cambiado lo bastante.
    pub fn pong(&mut self, sent: f64, server: f64, now: f64) -> bool {
        let trip = now - sent;
        // Si el PC ha dormido o le han cambiado la hora entre medias, no dice nada.
        if !(0.0..5000.0).contains(&trip) {
            return false;
        }
        if self.seen.len() == KEPT {
            self.seen.pop_front();
        }
        self.seen.push_back((trip, server - (sent + now) / 2.0));
        // La que menos ha tardado es la que menos se puede equivocar.
        let best = self.seen.iter().min_by(|a, b| a.0.total_cmp(&b.0)).map_or(self.offset, |x| x.1);
        let moved = (best - self.offset).abs() > 10.0;
        if moved {
            self.offset = best;
        }
        moved
    }
    pub fn to_local(&self, server: f64) -> f64 {
        server - self.offset
    }
    pub fn to_server(&self, local: f64) -> f64 {
        local + self.offset
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_quickest_answer_wins() {
        let mut s = Sync::default();
        s.guess(10_300.0, 0.0);
        // El servicio va 10 s por delante. La primera respuesta tarda más en volver que en ir.
        assert!(s.pong(0.0, 10_050.0, 400.0));
        assert!((s.to_server(0.0) - 9850.0).abs() < 1.0);
        assert!(s.pong(1000.0, 11_020.0, 1040.0));
        assert_eq!(s.to_server(5.0), 10_005.0);
        assert_eq!(s.to_local(10_005.0), 5.0);
        // Las lentas ya no lo mueven, y las imposibles tampoco.
        assert!(!s.pong(2000.0, 12_400.0, 2500.0));
        assert!(!s.pong(9000.0, 0.0, 3000.0) && !s.pong(0.0, 0.0, 99_000.0));
        assert_eq!(s.to_server(5.0), 10_005.0);
    }

    #[test]
    fn a_clock_change_is_noticed_in_the_end() {
        let mut s = Sync::default();
        for i in 0..KEPT {
            s.pong(i as f64, i as f64 + 10.0, i as f64 + 20.0);
        }
        // Han puesto el PC en hora: 5 s de diferencia.
        for i in 0..KEPT {
            let t = 5000.0 + i as f64;
            s.pong(t, i as f64 + 10.0, t + 20.0);
        }
        assert!((s.to_server(5000.0) - 0.0).abs() < 1.0);
    }
}
