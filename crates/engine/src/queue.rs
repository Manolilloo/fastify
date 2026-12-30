//! La cola. No sabe nada de sonido: solo decide qué canción toca.

use serde::{Deserialize, Serialize};

/// Una canción puesta en la cola. `uid` la distingue si está dos veces.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item {
    pub uid: u64,
    pub song: i64,
    /// La ha puesto la app para que la música no se acabe.
    #[serde(default)]
    pub auto: bool,
}

/// De dónde se puso una tanda de canciones.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Origin {
    Playlist { id: i64 },
    Album { id: String },
}

impl Origin {
    /// Como se guarda en el historial.
    pub fn key(&self) -> String {
        match self {
            Self::Playlist { id } => format!("playlist:{id}"),
            Self::Album { id } => format!("album:{id}"),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Repeat {
    #[default]
    Off,
    All,
    One,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Queue {
    /// En el orden en que van a sonar.
    items: Vec<Item>,
    current: Option<usize>,
    /// Orden de antes de mezclar. Vacío si no se ha mezclado.
    original: Vec<u64>,
    shuffle: bool,
    repeat: Repeat,
    last_uid: u64,
    seed: u64,
    /// De dónde salieron las puestas de una vez, y su primer y último `uid`. Lo añadido después no es de ahí.
    #[serde(default)]
    from: Option<(Origin, u64, u64)>,
}

impl Queue {
    pub fn new(seed: u64) -> Self {
        Self { seed: seed | 1, ..Default::default() }
    }
    /// La de una jam: el orden y los números los pone el servicio.
    pub fn shared(items: Vec<Item>, current: Option<u64>) -> Self {
        let current = items.iter().position(|i| Some(i.uid) == current);
        Self { items, current, seed: 1, ..Default::default() }
    }
    pub fn items(&self) -> &[Item] {
        &self.items
    }
    pub fn index(&self) -> Option<usize> {
        self.current
    }
    pub fn current(&self) -> Option<Item> {
        self.items.get(self.current?).copied()
    }
    pub fn shuffle(&self) -> bool {
        self.shuffle
    }
    pub fn repeat(&self) -> Repeat {
        self.repeat
    }
    pub fn set_repeat(&mut self, r: Repeat) {
        self.repeat = r;
    }

    fn make(&mut self, songs: &[i64]) -> Vec<Item> {
        songs
            .iter()
            .map(|&song| {
                self.last_uid += 1;
                Item { uid: self.last_uid, song, auto: false }
            })
            .collect()
    }

    /// Cambia la cola entera. Con aleatorio y sin punto de partida, empieza por cualquiera.
    pub fn replace(&mut self, songs: &[i64], start: Option<usize>) {
        self.items = self.make(songs);
        self.original.clear();
        self.from = None;
        self.current = (!songs.is_empty()).then(|| start.unwrap_or(0).min(songs.len() - 1));
        if self.shuffle {
            if start.is_none() && !songs.is_empty() {
                self.current = Some(self.random(songs.len()));
            }
            self.mix();
        }
    }

    /// Dice de dónde viene lo que se acaba de poner con `replace`.
    pub fn set_from(&mut self, from: Option<Origin>) {
        let ids = self.items.iter().map(|i| i.uid);
        self.from = from.and_then(|f| Some((f, ids.clone().min()?, ids.max()?)));
    }

    pub fn from_of(&self, uid: u64) -> Option<&Origin> {
        self.from.as_ref().filter(|(_, a, b)| (*a..=*b).contains(&uid)).map(|f| &f.0)
    }

    /// Al final, pero siempre antes que lo automático.
    pub fn append(&mut self, songs: &[i64]) {
        let new = self.make(songs);
        let first = self.auto_at();
        if self.shuffle {
            let auto = self.items.get(first).map(|i| i.uid);
            let o = self.original.iter().position(|u| Some(*u) == auto).unwrap_or(self.original.len());
            self.original.splice(o..o, new.iter().map(|i| i.uid));
        }
        self.items.splice(first..first, new);
        self.current = self.current.or((first < self.items.len()).then_some(first));
    }

    /// Dónde empieza lo automático que queda por sonar.
    fn auto_at(&self) -> usize {
        let next = self.current.map_or(0, |c| c + 1);
        self.items.iter().skip(next).position(|i| i.auto).map_or(self.items.len(), |p| next + p)
    }

    /// Música parecida, detrás de todo.
    pub fn extend_auto(&mut self, songs: &[i64]) {
        let mut new = self.make(songs);
        new.iter_mut().for_each(|i| i.auto = true);
        if self.shuffle {
            self.original.extend(new.iter().map(|i| i.uid));
        }
        self.items.extend(new);
    }

    /// Quita lo automático que aún no ha sonado.
    pub fn drop_auto(&mut self) {
        let next = self.current.map_or(0, |c| c + 1);
        let mut n = 0;
        self.items.retain(|i| {
            n += 1;
            n <= next || !i.auto
        });
        self.forget_missing();
    }

    /// Cuántas quedan detrás de la actual.
    pub fn upcoming(&self) -> usize {
        self.items.len() - self.current.map_or(0, |c| c + 1)
    }

    /// Justo detrás de la que suena.
    pub fn play_next(&mut self, songs: &[i64]) {
        let Some(at) = self.current else { return self.append(songs) };
        let new = self.make(songs);
        if self.shuffle {
            let uid = self.items[at].uid;
            let o = self.original.iter().position(|u| *u == uid).map_or(self.original.len(), |p| p + 1);
            self.original.splice(o..o, new.iter().map(|i| i.uid));
        }
        self.items.splice(at + 1..at + 1, new);
    }

    /// Quita una. Devuelve si era la que sonaba; entonces la actual pasa a ser la que le seguía.
    pub fn remove(&mut self, uid: u64) -> bool {
        let Some(i) = self.items.iter().position(|x| x.uid == uid) else { return false };
        self.items.remove(i);
        self.original.retain(|u| *u != uid);
        match self.current {
            Some(c) if i < c => self.current = Some(c - 1),
            Some(c) if i == c => {
                self.current = (c < self.items.len()).then_some(c);
                return true;
            }
            _ => {}
        }
        false
    }

    /// Lleva una canción a otro sitio, contando desde cero.
    pub fn move_to(&mut self, uid: u64, to: usize) {
        let Some(from) = self.items.iter().position(|x| x.uid == uid) else { return };
        let playing = self.current().map(|c| c.uid);
        let mut it = self.items.remove(from);
        // Colocarla a mano es elegirla.
        it.auto = false;
        self.items.insert(to.min(self.items.len()), it);
        self.current = playing.and_then(|u| self.items.iter().position(|x| x.uid == u));
    }

    /// Deja solo lo que ya ha sonado y la actual.
    pub fn clear_upcoming(&mut self) {
        let keep = self.current.map_or(0, |c| c + 1);
        self.items.truncate(keep);
        self.forget_missing();
    }

    fn forget_missing(&mut self) {
        let left: std::collections::HashSet<u64> = self.items.iter().map(|i| i.uid).collect();
        self.original.retain(|u| left.contains(u));
    }

    pub fn clear(&mut self) {
        self.items.clear();
        self.original.clear();
        self.current = None;
    }

    pub fn jump(&mut self, uid: u64) -> bool {
        let found = self.items.iter().position(|x| x.uid == uid);
        self.current = found.or(self.current);
        found.is_some()
    }

    /// Cuál iría detrás. `auto`: porque ha terminado la actual, y no porque se pida la siguiente.
    pub fn peek(&self, auto: bool) -> Option<Item> {
        let c = self.current?;
        if auto && self.repeat == Repeat::One {
            return self.current();
        }
        match self.items.get(c + 1) {
            Some(i) => Some(*i),
            None if self.repeat != Repeat::Off => self.items.first().copied(),
            None => None,
        }
    }

    /// Las `n` que van detrás, sin dar la vuelta.
    pub fn after(&self, n: usize) -> impl Iterator<Item = Item> {
        self.items.iter().skip(self.current.map_or(usize::MAX, |c| c + 1)).take(n).copied()
    }

    pub fn advance(&mut self, auto: bool) -> Option<Item> {
        let next = self.peek(auto)?;
        self.jump(next.uid);
        Some(next)
    }

    pub fn back(&mut self) -> Option<Item> {
        let c = self.current?;
        self.current = match c {
            0 if self.repeat != Repeat::Off => Some(self.items.len() - 1),
            0 => Some(0),
            _ => Some(c - 1),
        };
        self.current()
    }

    pub fn set_shuffle(&mut self, on: bool) {
        if on == self.shuffle {
            return;
        }
        self.shuffle = on;
        if on {
            self.mix();
        } else {
            let playing = self.current().map(|c| c.uid);
            let place: std::collections::HashMap<u64, usize> = self.original.drain(..).enumerate().map(|(i, u)| (u, i)).collect();
            self.items.sort_by_key(|i| place.get(&i.uid).copied().unwrap_or(usize::MAX));
            self.current = playing.and_then(|u| self.items.iter().position(|x| x.uid == u));
        }
    }

    /// La que suena se queda la primera y el resto se mezcla. Lo automático sigue al final.
    fn mix(&mut self) {
        self.original = self.items.iter().map(|i| i.uid).collect();
        if let Some(c) = self.current {
            self.items.swap(0, c);
            self.current = Some(0);
        }
        for i in (2..self.items.len()).rev() {
            let j = 1 + self.random(i);
            self.items.swap(i, j);
        }
        let current = self.current.map(|c| self.items[c].uid);
        self.items.sort_by_key(|i| i.auto && Some(i.uid) != current);
    }

    /// Entre 0 y n−1. xorshift: aquí no hace falta más.
    fn random(&mut self, n: usize) -> usize {
        let mut x = self.seed | 1;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.seed = x;
        ((x >> 16) % n as u64) as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn songs(q: &Queue) -> Vec<i64> {
        q.items().iter().map(|i| i.song).collect()
    }
    fn q(n: i64, start: usize) -> Queue {
        let mut q = Queue::new(42);
        q.replace(&(1..=n).collect::<Vec<_>>(), Some(start));
        q
    }
    fn uid(q: &Queue, song: i64) -> u64 {
        q.items().iter().find(|i| i.song == song).unwrap().uid
    }

    #[test]
    fn order_and_repeat() {
        let mut a = q(3, 1);
        assert_eq!(a.current().unwrap().song, 2);
        assert_eq!(a.advance(true).unwrap().song, 3);
        assert_eq!(a.advance(true), None);
        assert_eq!(a.current().unwrap().song, 3, "al acabar no se pierde el sitio");
        a.set_repeat(Repeat::All);
        assert_eq!(a.advance(true).unwrap().song, 1);
        assert_eq!(a.back().unwrap().song, 3);
        a.set_repeat(Repeat::One);
        assert_eq!(a.advance(true).unwrap().song, 3);
        assert_eq!(a.advance(false).unwrap().song, 1, "pedir la siguiente sale de la repetida");
        a.set_repeat(Repeat::Off);
        assert_eq!(a.back().unwrap().song, 1);
        let mut e = Queue::new(1);
        assert_eq!((e.advance(true), e.back(), e.peek(false)), (None, None, None));
        e.replace(&[], None);
        assert_eq!(e.current(), None);
        e.append(&[7]);
        assert_eq!(e.current().unwrap().song, 7);
    }

    #[test]
    fn shuffle_keeps_everything_and_comes_back() {
        let mut a = q(50, 10);
        a.set_shuffle(true);
        assert_eq!((a.index(), a.current().unwrap().song), (Some(0), 11));
        let mut s = songs(&a);
        assert_ne!(s[1..], (1..=50).filter(|x| *x != 11).collect::<Vec<_>>()[..]);
        s.sort();
        assert_eq!(s, (1..=50).collect::<Vec<_>>());
        for _ in 0..5 {
            a.advance(true);
        }
        let now = a.current().unwrap();
        a.play_next(&[99]);
        assert_eq!(a.peek(true).unwrap().song, 99);
        a.append(&[100]);
        a.remove(uid(&a, 20));
        a.set_shuffle(false);
        assert_eq!(a.current(), Some(now));
        let mut want: Vec<i64> = (1..=50).filter(|x| *x != 20).collect();
        want.insert(want.iter().position(|x| *x == now.song).unwrap() + 1, 99);
        want.push(100);
        assert_eq!(songs(&a), want);
        // Sin elegir por dónde empezar, no empieza siempre por la primera.
        a.set_shuffle(true);
        let first: std::collections::HashSet<i64> = (0..20)
            .map(|_| {
                a.replace(&[1, 2, 3, 4, 5], None);
                a.current().unwrap().song
            })
            .collect();
        assert!(first.len() > 2);
    }

    #[test]
    fn edit() {
        let mut a = q(5, 2);
        assert!(!a.remove(uid(&a, 1)));
        assert_eq!((a.index(), a.current().unwrap().song), (Some(1), 3));
        assert!(a.remove(uid(&a, 3)));
        assert_eq!(a.current().unwrap().song, 4);
        a.move_to(uid(&a, 5), 0);
        assert_eq!((songs(&a), a.current().unwrap().song), (vec![5, 2, 4], 4));
        a.move_to(uid(&a, 4), 0);
        assert_eq!((songs(&a), a.index()), (vec![4, 5, 2], Some(0)));
        a.clear_upcoming();
        assert_eq!(songs(&a), [4]);
        assert!(a.remove(uid(&a, 4)));
        assert_eq!(a.current(), None);
        // Quitar la última mientras suena: no queda actual, pero sí lo anterior.
        let mut b = q(2, 1);
        assert!(b.remove(uid(&b, 2)));
        assert_eq!((b.current(), b.items().len()), (None, 1));
        assert!(!b.jump(999));
    }

    #[test]
    fn automatic_ones_go_last() {
        let mut a = q(3, 1);
        a.extend_auto(&[50, 51, 52]);
        a.append(&[4]);
        a.play_next(&[9]);
        assert_eq!(songs(&a), [1, 2, 9, 3, 4, 50, 51, 52]);
        assert_eq!(a.upcoming(), 6);
        // Mezclar no las adelanta, y al volver cada una está en su sitio.
        a.set_shuffle(true);
        a.append(&[5]);
        assert_eq!(songs(&a)[0], 2);
        assert!(a.items()[..6].iter().all(|i| !i.auto) && a.items()[6..].iter().all(|i| i.auto));
        a.set_shuffle(false);
        assert_eq!(songs(&a), [1, 2, 9, 3, 4, 5, 50, 51, 52]);
        // Lo que se coloca a mano deja de ser automático. Lo que ya ha sonado se queda.
        a.move_to(uid(&a, 52), 2);
        a.jump(uid(&a, 50));
        a.drop_auto();
        assert_eq!(songs(&a), [1, 2, 52, 9, 3, 4, 5, 50]);
        // Una cola guardada por una versión anterior se sigue leyendo.
        assert!(!serde_json::from_str::<Item>(r#"{"uid":1,"song":2}"#).unwrap().auto);
    }

    #[test]
    fn same_song_twice() {
        let mut a = Queue::new(3);
        a.replace(&[1, 1, 1], Some(0));
        let second = a.items()[1].uid;
        a.remove(second);
        assert_eq!(a.items().len(), 2);
        assert_ne!(a.items()[0].uid, a.items()[1].uid);
        let back: Queue = serde_json::from_str(&serde_json::to_string(&a).unwrap()).unwrap();
        assert_eq!(back, a);
    }
}
