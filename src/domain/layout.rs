//! Tata letak otomatis: shape disusun berlapis mengikuti arah konektornya.
//!
//! Langkahnya: putuskan lingkaran, bagi ke lapisan, urutkan supaya garis jarang bersilangan,
//! lalu geser tiap lapisan sedekat mungkin ke tetangganya. Dihitung di sumbu (maju, samping),
//! jadi satu kode yang sama melayani arah ke bawah maupun ke kanan.
use super::element::Side;
use egui::{Pos2, Rect, Vec2, pos2, vec2};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Flow {
    Down,
    Right,
    /// Shape pertama di tengah, cabangnya dibagi ke kiri dan kanan. Kalau bukan pohon, sama dengan `Right`.
    Sides,
}

/// Cara sebuah konektor digambar di hasil tata letak.
#[derive(Clone, PartialEq, Debug)]
pub struct Track {
    pub sides: (Side, Side),
    pub via: Vec<Pos2>,
}

pub struct Layout {
    pub rects: Vec<Rect>,
    pub tracks: Vec<Track>,
}

/// Jarak antar shape di lapisan yang sama.
const NODE_GAP: f32 = 40.0;
/// Lebar jalur untuk konektor yang melewati sebuah lapisan.
const LANE: f32 = 20.0;
const PART_GAP: f32 = 80.0;
const SNAP: f32 = 10.0;

/// `gap` = jarak antar lapisan. Hasilnya mulai dari (0, 0).
pub fn arrange(sizes: &[Vec2], edges: &[(usize, usize)], flow: Flow, gap: f32) -> Layout {
    let flow = match flow {
        Flow::Sides if is_tree(sizes.len(), edges) => return both_sides(sizes, edges, gap),
        Flow::Sides => Flow::Right,
        other => other,
    };
    let mut out = Layout {
        rects: vec![Rect::ZERO; sizes.len()],
        tracks: vec![Track { sides: forward(flow), via: vec![] }; edges.len()],
    };
    let parts = components(sizes.len(), edges);
    let done: Vec<Part> = parts.iter().map(|nodes| Part::arrange(nodes, sizes, edges, flow, gap)).collect();
    for (part, at) in done.iter().zip(shelves(&done)) {
        for (n, r) in &part.rects {
            out.rects[*n] = snapped(r.translate(at));
        }
        for (e, track) in &part.tracks {
            let via = track.via.iter().map(|p| round(*p + at)).collect();
            out.tracks[*e] = Track { via, ..track.clone() };
        }
    }
    out
}

fn round(p: Pos2) -> Pos2 {
    pos2((p.x / SNAP).round() * SNAP, (p.y / SNAP).round() * SNAP)
}

/// Tengahnya yang dipaskan ke grid, supaya konektor antar shape beda ukuran tetap lurus.
fn snapped(r: Rect) -> Rect {
    Rect::from_center_size(round(r.center()), r.size())
}

fn forward(flow: Flow) -> (Side, Side) {
    if flow == Flow::Down { (Side::Bottom, Side::Top) } else { (Side::Right, Side::Left) }
}

/// Kelompok shape yang saling tersambung, urut kemunculan.
fn components(n: usize, edges: &[(usize, usize)]) -> Vec<Vec<usize>> {
    let mut parent: Vec<usize> = (0..n).collect();
    fn root(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    for (a, b) in edges {
        let (a, b) = (root(&mut parent, *a), root(&mut parent, *b));
        parent[a.max(b)] = a.min(b);
    }
    let mut parts: Vec<Vec<usize>> = vec![vec![]; n];
    for i in 0..n {
        parts[root(&mut parent, i)].push(i);
    }
    parts.retain(|p| !p.is_empty());
    parts
}

/// Tata kelompok seperti buku di rak, kira-kira selebar layar.
fn shelves(parts: &[Part]) -> Vec<Vec2> {
    let area: f32 = parts.iter().map(|p| (p.size.x + PART_GAP) * (p.size.y + PART_GAP)).sum();
    let widest = parts.iter().map(|p| p.size.x).fold(0.0, f32::max);
    let limit = widest.max((area * 1.8).sqrt());
    let (mut at, mut row) = (Vec2::ZERO, 0.0f32);
    parts
        .iter()
        .map(|p| {
            if at.x > 0.0 && at.x + p.size.x > limit {
                at = vec2(0.0, at.y + row + PART_GAP);
                row = 0.0;
            }
            let here = at;
            at.x += p.size.x + PART_GAP;
            row = row.max(p.size.y);
            here
        })
        .collect()
}

/// Satu kelompok yang sudah jadi, mulai dari (0, 0).
struct Part {
    size: Vec2,
    rects: Vec<(usize, Rect)>,
    tracks: Vec<(usize, Track)>,
}

/// Titik di dalam lapisan: shape asli, atau jalur lewat konektor yang panjang.
struct Vertex {
    /// Ukuran di sumbu (maju, samping).
    along: f32,
    across: f32,
    rank: usize,
    ups: Vec<usize>,
    downs: Vec<usize>,
    lane: bool,
    /// Posisi tengah di sumbu samping.
    x: f32,
}

struct Chain {
    edge: usize,
    /// Konektornya melawan arah.
    back: bool,
    /// Dari lapisan atas ke bawah, termasuk kedua ujungnya.
    path: Vec<usize>,
}

impl Part {
    fn arrange(nodes: &[usize], sizes: &[Vec2], edges: &[(usize, usize)], flow: Flow, gap: f32) -> Self {
        let mut local = std::collections::HashMap::new();
        nodes.iter().enumerate().for_each(|(i, n)| {
            local.insert(*n, i);
        });
        let own: Vec<(usize, usize, usize)> = edges
            .iter()
            .enumerate()
            .filter(|(_, (a, b))| a != b)
            .filter_map(|(e, (a, b))| Some((e, *local.get(a)?, *local.get(b)?)))
            .collect();
        let pairs: Vec<(usize, usize)> = own.iter().map(|e| (e.1, e.2)).collect();
        let back = back_edges(nodes.len(), &pairs);
        let down: Vec<(usize, usize)> =
            pairs.iter().zip(&back).map(|(&(a, b), &r)| if r { (b, a) } else { (a, b) }).collect();
        let rank = ranks(nodes.len(), &down);
        let down_flow = flow == Flow::Down;
        let mut v: Vec<Vertex> = nodes
            .iter()
            .zip(&rank)
            .map(|(n, rank)| {
                let s = if down_flow { sizes[*n].yx() } else { sizes[*n] };
                Vertex {
                    along: s.x,
                    across: s.y,
                    rank: *rank,
                    ups: vec![],
                    downs: vec![],
                    lane: false,
                    x: 0.0,
                }
            })
            .collect();
        let chains: Vec<Chain> = own
            .iter()
            .enumerate()
            .map(|(i, e)| Chain { edge: e.0, back: back[i], path: chain(&mut v, down[i]) })
            .collect();

        let layers = ordered_layers(&v);
        spread(&mut v, &layers);
        chains.iter().for_each(|c| straighten(&mut v, &layers, c));

        // Posisi maju: tiap lapisan setebal shape terbesarnya.
        let mut mains = vec![];
        let mut main = 0.0;
        for l in &layers {
            let thick = l.iter().map(|i| v[*i].along).fold(0.0, f32::max);
            mains.push((main, main + thick));
            main += thick + gap;
        }
        let left = v.iter().map(|q| q.x - q.across / 2.0).fold(f32::INFINITY, f32::min);
        v.iter_mut().for_each(|q| q.x -= left);
        let wide = v.iter().map(|q| q.x + q.across / 2.0).fold(0.0, f32::max);
        let place =
            |along: f32, across: f32| if down_flow { pos2(across, along) } else { pos2(along, across) };

        let rects = nodes
            .iter()
            .enumerate()
            .map(|(i, n)| {
                let (from, to) = mains[v[i].rank];
                (*n, Rect::from_center_size(place((from + to) / 2.0, v[i].x), sizes[*n]))
            })
            .collect();

        let mut seen = std::collections::HashSet::new();
        let tracks = chains
            .iter()
            .map(|c| {
                let twin = !seen.insert((c.path[0], c.path[c.path.len() - 1], c.back));
                (c.edge, track(c, &v, &mains, gap, flow, twin, &place))
            })
            .collect();
        Part { size: place(main - gap, wide).to_vec2(), rects, tracks }
    }
}

/// Konektor mana yang harus dibalik supaya nggak ada lingkaran.
fn back_edges(n: usize, edges: &[(usize, usize)]) -> Vec<bool> {
    let mut out: Vec<Vec<usize>> = vec![vec![]; n];
    let mut fed = vec![false; n];
    for (e, (a, b)) in edges.iter().enumerate() {
        out[*a].push(e);
        fed[*b] = true;
    }
    let mut back = vec![false; edges.len()];
    // 0 = belum, 1 = sedang ditelusuri, 2 = selesai.
    let mut state = vec![0u8; n];
    let starts = (0..n).filter(|i| !fed[*i]).chain((0..n).filter(|i| fed[*i]));
    for s in starts {
        if state[s] != 0 {
            continue;
        }
        state[s] = 1;
        let mut stack = vec![(s, 0)];
        while let Some((i, next)) = stack.last_mut() {
            let Some(&e) = out[*i].get(*next) else {
                state[*i] = 2;
                stack.pop();
                continue;
            };
            *next += 1;
            let to = edges[e].1;
            match state[to] {
                0 => {
                    state[to] = 1;
                    stack.push((to, 0));
                }
                1 => back[e] = true,
                _ => {}
            }
        }
    }
    back
}

/// Lapisan tiap titik: sejauh jalur terpanjang dari awal.
fn ranks(n: usize, edges: &[(usize, usize)]) -> Vec<usize> {
    let mut waiting = vec![0; n];
    let mut out: Vec<Vec<usize>> = vec![vec![]; n];
    for (a, b) in edges {
        out[*a].push(*b);
        waiting[*b] += 1;
    }
    let sources: Vec<usize> = (0..n).filter(|i| waiting[*i] == 0).collect();
    let mut rank = vec![0; n];
    let mut queue = sources.clone();
    while let Some(i) = queue.pop() {
        for &b in &out[i] {
            rank[b] = rank[b].max(rank[i] + 1);
            waiting[b] -= 1;
            if waiting[b] == 0 {
                queue.push(b);
            }
        }
    }
    // Titik awal didekatkan ke tujuannya, jangan semuanya menumpuk di lapisan pertama.
    for s in sources {
        if let Some(near) = out[s].iter().map(|b| rank[*b]).min() {
            rank[s] = near - 1;
        }
    }
    let first = rank.iter().copied().min().unwrap_or(0);
    rank.iter().map(|r| r - first).collect()
}

/// Sambungkan dua titik, lewat satu jalur di tiap lapisan di antaranya.
fn chain(v: &mut Vec<Vertex>, (a, b): (usize, usize)) -> Vec<usize> {
    let mut path = vec![a];
    for rank in v[a].rank + 1..v[b].rank {
        path.push(v.len());
        v.push(Vertex { along: 0.0, across: LANE, rank, ups: vec![], downs: vec![], lane: true, x: 0.0 });
    }
    path.push(b);
    for w in path.windows(2) {
        v[w[0]].downs.push(w[1]);
        v[w[1]].ups.push(w[0]);
    }
    path
}

fn mean(it: impl Iterator<Item = f32>) -> Option<f32> {
    let (sum, n) = it.fold((0.0, 0), |(s, n), x| (s + x, n + 1));
    (n > 0).then(|| sum / n as f32)
}

/// Urutan di tiap lapisan, dipilih yang persilangannya paling sedikit.
fn ordered_layers(v: &[Vertex]) -> Vec<Vec<usize>> {
    let count = v.iter().map(|q| q.rank + 1).max().unwrap_or(0);
    let mut layers = vec![vec![]; count];
    let mut seen = vec![false; v.len()];
    let mut starts: Vec<usize> = (0..v.len()).collect();
    starts.sort_by_key(|i| v[*i].rank);
    for s in starts {
        let mut stack = vec![s];
        while let Some(i) = stack.pop() {
            if !std::mem::replace(&mut seen[i], true) {
                layers[v[i].rank].push(i);
                stack.extend(v[i].downs.iter().rev());
            }
        }
    }
    let mut best = (crossings(v, &layers), layers.clone());
    for round in 0..12 {
        if best.0 == 0 {
            break;
        }
        let down = round % 2 == 0;
        let mut at = vec![0.0; v.len()];
        let note = |at: &mut Vec<f32>, l: &[usize]| l.iter().enumerate().for_each(|(k, i)| at[*i] = k as f32);
        layers.iter().for_each(|l| note(&mut at, l));
        let turns: Vec<usize> = if down { (1..count).collect() } else { (0..count - 1).rev().collect() };
        for r in turns {
            let key = |i: usize| {
                let near = if down { &v[i].ups } else { &v[i].downs };
                mean(near.iter().map(|n| at[*n])).unwrap_or(at[i])
            };
            let mut keyed: Vec<(f32, usize)> = layers[r].iter().map(|i| (key(*i), *i)).collect();
            keyed.sort_by(|a, b| a.0.total_cmp(&b.0));
            layers[r] = keyed.into_iter().map(|k| k.1).collect();
            note(&mut at, &layers[r]);
        }
        let n = crossings(v, &layers);
        if n < best.0 {
            best = (n, layers.clone());
        }
    }
    best.1
}

fn crossings(v: &[Vertex], layers: &[Vec<usize>]) -> usize {
    let mut at = vec![0; v.len()];
    layers.iter().for_each(|l| l.iter().enumerate().for_each(|(k, i)| at[*i] = k));
    let mut n = 0;
    for l in layers {
        // Tujuan semua garis, urut dari kiri; tiap pasangan yang terbalik = satu persilangan.
        let mut ends: Vec<usize> = vec![];
        for i in l {
            let mut to: Vec<usize> = v[*i].downs.iter().map(|d| at[*d]).collect();
            to.sort_unstable();
            n += to.iter().map(|t| ends.iter().filter(|e| *e > t).count()).sum::<usize>();
            ends.extend(to);
        }
    }
    n
}

/// Geser tiap lapisan bolak-balik ke tengah tetangganya sampai tenang.
fn spread(v: &mut [Vertex], layers: &[Vec<usize>]) {
    for l in layers {
        let mut x = 0.0;
        for i in l {
            v[*i].x = x + v[*i].across / 2.0;
            x += v[*i].across + NODE_GAP;
        }
    }
    for _ in 0..24 {
        for l in layers.iter().skip(1) {
            settle(v, l, |q| &q.ups);
        }
        for l in layers.iter().rev().skip(1) {
            settle(v, l, |q| &q.downs);
        }
    }
}

/// Luruskan jalur sebuah konektor panjang kalau ada satu posisi yang lowong di semua lapisannya.
fn straighten(v: &mut [Vertex], layers: &[Vec<usize>], c: &Chain) {
    let lanes = &c.path[1..c.path.len() - 1];
    let (mut from, mut to) = (f32::NEG_INFINITY, f32::INFINITY);
    for i in lanes {
        let layer = &layers[v[*i].rank];
        let Some(k) = layer.iter().position(|n| n == i) else { return };
        let apart = |n: usize| (v[n].across + LANE) / 2.0 + if v[n].lane { 0.0 } else { NODE_GAP / 2.0 };
        if k > 0 {
            from = from.max(v[layer[k - 1]].x + apart(layer[k - 1]));
        }
        if let Some(n) = layer.get(k + 1) {
            to = to.min(v[*n].x - apart(*n));
        }
    }
    let ends = [c.path[0], c.path[c.path.len() - 1]].map(|i| v[i].x);
    if from <= to && !lanes.is_empty() {
        // Kalau bisa, lurus juga dengan salah satu ujungnya.
        let near = |x: f32| (x.clamp(from, to) - x).abs();
        let mut aim = if near(ends[0]) <= near(ends[1]) { ends[0] } else { ends[1] };
        if c.back {
            // Garis balik keluar dari samping, jadi jalurnya di luar kedua ujungnya kalau muat.
            let sides = [c.path[0], c.path[c.path.len() - 1]].map(|i| (v[i].x, v[i].across / 2.0 + LANE));
            let right = sides.iter().map(|s| s.0 + s.1).fold(from, f32::max);
            let left = sides.iter().map(|s| s.0 - s.1).fold(to, f32::min);
            if right <= to {
                aim = right;
            } else if left >= from {
                aim = left;
            }
        }
        lanes.iter().for_each(|i| v[*i].x = aim.clamp(from, to));
    }
}

/// Tengah tetangganya: mediannya, supaya anak yang di tengah lurus dengan induknya.
/// Jalur konektor cuma dihitung kalau nggak ada shape, jadi garis memutar nggak menarik shape-nya.
fn wish(v: &[Vertex], near: &[usize]) -> Option<f32> {
    let of = |lane: bool| near.iter().filter(move |n| v[**n].lane == lane).map(|n| v[*n].x);
    let mut xs: Vec<f32> = of(false).collect();
    if xs.is_empty() {
        xs = of(true).collect();
    }
    xs.sort_by(f32::total_cmp);
    let n = xs.len();
    (n > 0).then(|| (xs[(n - 1) / 2] + xs[n / 2]) / 2.0)
}

/// Taruh satu lapisan sedekat mungkin ke posisi idamannya tanpa mengubah urutan atau bertumpuk.
/// Titik yang berebut tempat digabung jadi satu blok, dan blok itu ditaruh di rata-ratanya.
fn settle(v: &mut [Vertex], layer: &[usize], near: impl Fn(&Vertex) -> &Vec<usize>) {
    struct Block {
        sum: f32,
        weight: f32,
        len: usize,
    }
    let mut shifts = vec![];
    let mut blocks: Vec<Block> = vec![];
    let mut shift = 0.0;
    for (k, i) in layer.iter().enumerate() {
        if k > 0 {
            let prev = &v[layer[k - 1]];
            shift +=
                (prev.across + v[*i].across) / 2.0 + if prev.lane && v[*i].lane { 0.0 } else { NODE_GAP };
        }
        shifts.push(shift);
        let wish = wish(v, near(&v[*i])).unwrap_or(v[*i].x);
        // Shape diutamakan; jalur konektor yang mengalah minggir.
        let weight = if v[*i].lane { 0.01 } else { 1.0 };
        blocks.push(Block { sum: (wish - shift) * weight, weight, len: 1 });
        while let [.., a, b] = &blocks[..] {
            if a.sum / a.weight <= b.sum / b.weight {
                break;
            }
            let joined = Block { sum: a.sum + b.sum, weight: a.weight + b.weight, len: a.len + b.len };
            blocks.truncate(blocks.len() - 2);
            blocks.push(joined);
        }
    }
    let base = blocks.iter().flat_map(|b| std::iter::repeat_n(b.sum / b.weight, b.len));
    for ((i, base), shift) in layer.iter().zip(base).zip(shifts) {
        v[*i].x = base + shift;
    }
}

/// Sisi tempel dan titik belok untuk satu konektor. `twin` = pasangan yang sama sudah punya garis.
fn track(
    c: &Chain,
    v: &[Vertex],
    mains: &[(f32, f32)],
    gap: f32,
    flow: Flow,
    twin: bool,
    place: &impl Fn(f32, f32) -> Pos2,
) -> Track {
    let (top, bottom) = (&v[c.path[0]], &v[c.path[c.path.len() - 1]]);
    let lanes = &c.path[1..c.path.len() - 1];
    // Belok di sela antar lapisan, lalu lurus melewati lapisannya.
    let mut turns: Vec<(f32, f32)> = vec![];
    for i in lanes {
        let (from, to) = mains[v[*i].rank];
        turns.extend([(from - gap / 2.0, v[*i].x), (to + gap / 2.0, v[*i].x)]);
    }
    // Shape yang lebih pendek dari lapisannya: tanpa ini beloknya bisa jatuh di atas shape sebelahnya.
    if lanes.is_empty() && !c.back && (top.x - bottom.x).abs() >= 1.0 {
        let (band, next) = (mains[top.rank], mains[bottom.rank]);
        let start = (band.0 + band.1 + top.along) / 2.0;
        let stop = (next.0 + next.1 - bottom.along) / 2.0;
        let middle = (start + stop) / 2.0;
        if middle < band.1 + 10.0 || middle > next.0 - 10.0 {
            let turn = band.1 + gap / 2.0;
            turns.extend([(turn, top.x), (turn, bottom.x)]);
        }
    }
    let straight = turns.iter().all(|t| (t.1 - top.x).abs() < 1.0 && (t.1 - bottom.x).abs() < 1.0);
    if straight && !c.back {
        turns.clear();
    }
    let mut k = 1;
    while k + 1 < turns.len() {
        let same = |a: (f32, f32), b: (f32, f32)| (a.1 - b.1).abs() < 1.0;
        if same(turns[k - 1], turns[k]) && same(turns[k], turns[k + 1]) {
            turns.remove(k);
        } else {
            k += 1;
        }
    }
    let (before, after) =
        if flow == Flow::Down { (Side::Left, Side::Right) } else { (Side::Top, Side::Bottom) };
    let beside = |q: &Vertex, lane: Option<&(f32, f32)>| {
        if lane.map_or(twin && !c.back, |l| l.1 < q.x) { before } else { after }
    };
    let sides = if c.back || twin && lanes.is_empty() {
        (beside(top, turns.first()), beside(bottom, turns.last()))
    } else {
        forward(flow)
    };
    let mut via: Vec<Pos2> = turns.iter().map(|t| place(t.0, t.1)).collect();
    if c.back {
        via.reverse();
        return Track { sides: (sides.1, sides.0), via };
    }
    Track { sides, via }
}

/// Semua shape bisa dicapai dari yang pertama, masing-masing lewat satu garis.
fn is_tree(n: usize, edges: &[(usize, usize)]) -> bool {
    let mut parents = vec![0; n];
    edges.iter().for_each(|e| parents[e.1] += 1);
    n > 0 && parents[0] == 0 && parents[1..].iter().all(|p| *p == 1) && components(n, edges).len() == 1
}

/// Peta pikiran: cabang dari shape pertama dibagi dua supaya kiri dan kanan seimbang.
fn both_sides(sizes: &[Vec2], edges: &[(usize, usize)], gap: f32) -> Layout {
    let mut side = vec![0i8; sizes.len()];
    let mut weight = [0usize; 2];
    let branches: Vec<usize> = edges.iter().filter(|e| e.0 == 0).map(|e| e.1).collect();
    let mut groups = vec![];
    for b in branches {
        let mut members = vec![b];
        let mut k = 0;
        while k < members.len() {
            let from = members[k];
            members.extend(edges.iter().filter(|e| e.0 == from).map(|e| e.1));
            k += 1;
        }
        groups.push(members);
    }
    // Setengah pertama ke kanan, sisanya ke kiri, jadi urutannya tetap enak dibaca.
    let total: usize = groups.iter().map(Vec::len).sum();
    for g in groups {
        let left = weight[0] > 0 && (weight[0] + g.len() / 2) * 2 > total;
        weight[left as usize] += g.len();
        g.iter().for_each(|i| side[*i] = if left { -1 } else { 1 });
    }

    let mut out = Layout {
        rects: vec![Rect::ZERO; sizes.len()],
        tracks: vec![Track { sides: forward(Flow::Right), via: vec![] }; edges.len()],
    };
    for dir in [1i8, -1] {
        let nodes: Vec<usize> = (0..sizes.len()).filter(|i| *i == 0 || side[*i] == dir).collect();
        let find = |n: usize| nodes.iter().position(|m| *m == n);
        let own: Vec<(usize, (usize, usize))> =
            edges.iter().enumerate().filter_map(|(e, (a, b))| Some((e, (find(*a)?, find(*b)?)))).collect();
        let part_sizes: Vec<Vec2> = nodes.iter().map(|n| sizes[*n]).collect();
        let pairs: Vec<_> = own.iter().map(|e| e.1).collect();
        let half = arrange(&part_sizes, &pairs, Flow::Right, gap);
        let root = half.rects[0].center();
        let turn = |p: Pos2| pos2((p.x - root.x) * dir as f32, p.y - root.y);
        for (i, n) in nodes.iter().enumerate() {
            out.rects[*n] = Rect::from_center_size(turn(half.rects[i].center()), sizes[*n]);
        }
        for ((e, _), t) in own.iter().zip(&half.tracks) {
            let flip =
                |s: Side| if dir < 0 && matches!(s, Side::Left | Side::Right) { s.opposite() } else { s };
            out.tracks[*e] = Track {
                sides: (flip(t.sides.0), flip(t.sides.1)),
                via: t.via.iter().map(|p| turn(*p)).collect(),
            };
        }
    }
    let min = out.rects.iter().fold(Rect::NOTHING, |a, r| a.union(*r)).min.to_vec2();
    let min = round(min.to_pos2()).to_vec2();
    out.rects.iter_mut().for_each(|r| *r = r.translate(-min));
    out.tracks.iter_mut().flat_map(|t| &mut t.via).for_each(|p| *p -= min);
    out
}
