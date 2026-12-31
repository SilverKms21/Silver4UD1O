//! Clipes: trechos (início, fim), em quadros, dentro de cada faixa
use super::*;

pub type Clips = Vec<(usize, usize)>;

/// Posição livre (sem sobrepor outros clipes) mais próxima da desejada
pub fn free_pos(clips: &Clips, len: usize, want: usize, skip: Option<usize>) -> usize {
    let others: Clips = clips.iter().enumerate().filter(|(k, _)| Some(*k) != skip).map(|(_, c)| *c).collect();
    let mut tries = vec![want, 0];
    for &(s, e) in &others {
        tries.push(e);
        tries.extend(s.checked_sub(len));
    }
    tries.into_iter()
        .filter(|&p| others.iter().all(|&(s, e)| p + len <= s || p >= e))
        .min_by_key(|&p| p.abs_diff(want))
        .unwrap_or(want)
}

pub fn ripple_remove(clips: &mut Clips, a: usize, b: usize) {
    let map = |p: usize| if p < a { p } else if p < b { a } else { p - (b - a) };
    for c in clips.iter_mut() { *c = (map(c.0), map(c.1)); }
    clips.retain(|c| c.1 > c.0);
}

pub fn ripple_insert(clips: &mut Clips, at: usize, n: usize) {
    let mut out = vec![(at, at + n)];
    for &(s, e) in clips.iter() {
        if s >= at { out.push((s + n, e + n)); }
        else if e > at { out.push((s, at)); out.push((at + n, e + n)); }
        else { out.push((s, e)); }
    }
    out.sort();
    *clips = out;
}

impl Track {
    /// Grava as amostras como um clipe novo na posição `at`
    pub fn put(&mut self, at: usize, data: &[f32]) {
        let (ch, n) = (self.audio.ch, data.len() / self.audio.ch);
        if n == 0 { return; }
        let end = (at + n) * ch;
        if end > self.audio.data.len() { self.audio.data.resize(end, 0.0); }
        self.audio.data[at * ch..end].copy_from_slice(data);
        self.clips.push((at, at + n));
        self.clips.sort();
    }
}

impl App {
    pub fn new_track(&mut self) {
        self.stop();
        self.snapshot();
        if self.rate == 0 { self.rate = 48000; }
        let audio = Audio { data: Vec::new(), ch: 1, rate: self.rate };
        let name = format!("{} {}", tr("Faixa"), self.tracks.len() + 1);
        self.tracks.push(Track { name, audio, vol: 0.0, mute: false, solo: false, pan: 0.0, clips: Vec::new() });
        self.active = self.tracks.len() - 1;
        self.sel = (self.sel.0, self.sel.0);
    }

    /// Divide o clipe da faixa ativa na posição do cursor
    pub fn split(&mut self) {
        let at = self.sel.0;
        let Some(t) = self.tracks.get(self.active) else { return };
        let Some(k) = t.clips.iter().position(|&(s, e)| at > s && at < e) else { return };
        self.stop();
        self.snapshot();
        let clips = &mut self.tracks[self.active].clips;
        let (s, e) = clips[k];
        clips[k] = (s, at);
        clips.insert(k + 1, (at, e));
        self.sel = (at, at);
    }

    /// Remove o clipe e deixa o espaço vazio (os outros não saem do lugar)
    pub fn remove_clip(&mut self, i: usize, k: usize) {
        if self.rec.is_some() { return; }
        self.stop();
        self.snapshot();
        let t = &mut self.tracks[i];
        let ch = t.audio.ch;
        let (s, e) = t.clips.remove(k);
        t.audio.data[s * ch..e * ch].fill(0.0);
        let end = t.clips.iter().map(|c| c.1).max().unwrap_or(0);
        t.audio.data.truncate(end * ch);
        self.sel = (s, s);
    }

    /// Junta o clipe `k` com o seguinte, encostando o segundo no primeiro
    pub fn join(&mut self, i: usize, k: usize) {
        if self.rec.is_some() || k + 1 >= self.tracks[i].clips.len() { return; }
        self.stop();
        self.snapshot();
        let t = &mut self.tracks[i];
        let ch = t.audio.ch;
        let (s, e) = t.clips[k];
        let (s2, e2) = t.clips.remove(k + 1);
        let part = t.audio.data[s2 * ch..e2 * ch].to_vec();
        t.audio.data[s2 * ch..e2 * ch].fill(0.0);
        let end = e + e2 - s2;
        t.audio.data[e * ch..end * ch].copy_from_slice(&part);
        t.clips[k] = (s, end);
        let last = t.clips.iter().map(|c| c.1).max().unwrap_or(0);
        t.audio.data.truncate(last * ch);
        self.sel = (s, end);
    }

    /// Move o clipe `k` da faixa `i` para a posição `to` da faixa `j`
    pub fn move_clip(&mut self, i: usize, k: usize, j: usize, to: usize) {
        if self.rec.is_some() || j >= self.tracks.len() { return; }
        let Some(&(s, e)) = self.tracks.get(i).and_then(|t| t.clips.get(k)) else { return };
        if i == j && s == to { return; }
        self.stop();
        self.snapshot();
        let src = &mut self.tracks[i];
        let ch = src.audio.ch;
        let part = Audio { data: src.audio.data[s * ch..e * ch].to_vec(), ch, rate: src.audio.rate };
        src.audio.data[s * ch..e * ch].fill(0.0);
        src.clips.remove(k);
        let end = src.clips.iter().map(|c| c.1).max().unwrap_or(0);
        src.audio.data.truncate(end * ch);
        let dst = &mut self.tracks[j];
        let part = convert(&part, dst.audio.rate, dst.audio.ch); // mono <-> estéreo
        dst.put(to, &part.data);
        self.active = j;
        self.sel = (to, to + e - s);
    }
}

impl App {
    /// Clipe da faixa ativa que está exatamente selecionado
    pub fn selected_clip(&self) -> Option<usize> {
        self.tracks.get(self.active)?.clips.iter().position(|&c| c == self.sel)
    }

    pub fn remove_active_track(&mut self) {
        if self.rec.is_some() || self.active >= self.tracks.len() { return; }
        self.stop();
        self.snapshot();
        self.tracks.remove(self.active);
        self.active = self.active.min(self.tracks.len().saturating_sub(1));
        self.track_selected &= !self.tracks.is_empty();
    }

    pub fn paste_track(&mut self) {
        if self.rec.is_some() { return; }
        let Some(t) = self.track_clip.clone() else { return };
        self.stop();
        self.snapshot();
        let at = (self.active + 1).min(self.tracks.len());
        self.tracks.insert(at, t);
        self.active = at;
    }

    /// Troca a faixa ativa com a de cima ou a de baixo
    pub fn reorder_track(&mut self, down: bool) {
        let to = if down { self.active + 1 } else { self.active.wrapping_sub(1) };
        if self.rec.is_some() || to >= self.tracks.len() { return; }
        self.stop();
        self.snapshot();
        self.tracks.swap(self.active, to);
        self.active = to;
    }

    /// Desloca no tempo todo o áudio da faixa ativa
    pub fn shift_track(&mut self, forward: bool, step: usize) {
        if self.rec.is_some() { return; }
        let Some(first) = self.tracks.get(self.active).and_then(|t| t.clips.first()).map(|c| c.0) else { return };
        let n = if forward { step } else { step.min(first) };
        if n == 0 { return; }
        self.stop();
        self.snapshot();
        let t = &mut self.tracks[self.active];
        let samples = n * t.audio.ch;
        if forward {
            t.audio.data.splice(0..0, std::iter::repeat(0.0).take(samples));
        } else {
            t.audio.data.drain(0..samples);
        }
        for c in &mut t.clips {
            *c = if forward { (c.0 + n, c.1 + n) } else { (c.0 - n, c.1 - n) };
        }
    }
}
