use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

pub const WIDTH: usize = 72;
pub const AREA: usize = WIDTH * WIDTH;
pub const SEA_LEVEL: f32 = 0.0;

#[derive(Clone, Copy, Serialize, PartialEq)]
pub enum Biome {
    Ocean,
    Beach,
    Meadow,
    Forest,
    Highland,
}

#[derive(Clone, Serialize)]
pub struct Tile {
    pub biome: Biome,
    pub elevation: f32,
    pub spring: bool,
    pub food_capacity: f32,
    pub timber: bool,
    pub stone: bool,
}

impl Tile {
    pub fn walkable(&self) -> bool {
        self.biome != Biome::Ocean
    }
}

pub fn xy(index: usize) -> (usize, usize) {
    (index % WIDTH, index / WIDTH)
}

pub fn distance(a: usize, b: usize) -> usize {
    let (ax, ay) = xy(a);
    let (bx, by) = xy(b);
    ax.abs_diff(bx) + ay.abs_diff(by)
}

pub fn neighbors(index: usize) -> impl Iterator<Item = usize> {
    let (x, y) = xy(index);
    [
        (x + 1 < WIDTH).then_some(index + 1),
        (y + 1 < WIDTH).then_some(index + WIDTH),
        (x > 0).then(|| index - 1),
        (y > 0).then(|| index - WIDTH),
    ]
    .into_iter()
    .flatten()
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Rng(u32);

impl Rng {
    pub fn new(seed: u32) -> Self {
        Self(seed)
    }

    pub fn next(&mut self) -> u32 {
        self.0 = self.0.wrapping_add(0x9e3779b9);
        mix(self.0)
    }

    pub fn unit(&mut self) -> f32 {
        unit(self.next())
    }
}

fn mix(mut value: u32) -> u32 {
    value ^= value >> 16;
    value = value.wrapping_mul(0x21f0aaad);
    value ^= value >> 15;
    value = value.wrapping_mul(0x735a2d97);
    value ^ (value >> 15)
}

fn unit(value: u32) -> f32 {
    (value >> 8) as f32 / 16_777_216.0
}

fn noise(seed: u32, x: f32, y: f32) -> f32 {
    let (ix, iy) = (x.floor() as i32, y.floor() as i32);
    let smooth = |t: f32| t * t * (3.0 - 2.0 * t);
    let u = smooth(x - ix as f32);
    let v = smooth(y - iy as f32);
    let sample = |dx: i32, dy: i32| {
        unit(mix(seed
            ^ ((ix + dx) as u32).wrapping_mul(73856093)
            ^ ((iy + dy) as u32).wrapping_mul(19349663)))
    };
    let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
    lerp(
        lerp(sample(0, 0), sample(1, 0), u),
        lerp(sample(0, 1), sample(1, 1), u),
        v,
    )
}

pub fn generate(seed: u32) -> Vec<Tile> {
    let mut tiles: Vec<_> = (0..AREA)
        .map(|index| {
            let (x, y) = xy(index);
            let x = x as f32 / (WIDTH - 1) as f32;
            let y = y as f32 / (WIDTH - 1) as f32;
            let center_x = (x - 0.50) * 2.0;
            let center_y = (y - 0.49) * 2.15;
            let radius = (center_x * center_x + center_y * center_y).sqrt();
            let broad = noise(seed, x * 5.0, y * 5.0);
            let fine = noise(seed ^ 19, x * 14.0, y * 14.0);
            let detail = noise(seed ^ 93, x * 40.0, y * 40.0);
            let elevation = 0.96 - radius * 1.15
                + (broad - 0.5) * 0.54
                + (fine - 0.5) * 0.27
                + (detail - 0.5) * 0.10;
            let moisture = noise(seed ^ 718, x * 9.0, y * 9.0) * 0.75 + detail * 0.25;
            let biome = match elevation {
                e if e <= SEA_LEVEL || x == 0.0 || y == 0.0 || x == 1.0 || y == 1.0 => Biome::Ocean,
                e if e < 0.065 => Biome::Beach,
                e if e > 0.66 => Biome::Highland,
                _ if moisture > 0.47 => Biome::Forest,
                _ => Biome::Meadow,
            };
            let plant = unit(mix(seed ^ (index as u32).wrapping_mul(3266489917)));
            let food_capacity = match biome {
                Biome::Forest if plant > 0.72 => 3.0 + moisture * 5.0,
                Biome::Meadow if plant > 0.80 => 2.0 + moisture * 4.0,
                _ => 0.0,
            };
            Tile {
                biome,
                elevation,
                spring: false,
                food_capacity,
                timber: biome == Biome::Forest && detail > 0.42,
                stone: (biome == Biome::Highland || biome == Biome::Beach) && detail > 0.56,
            }
        })
        .collect();

    let peak = tiles
        .iter()
        .enumerate()
        .max_by(|(_, a), (_, b)| a.elevation.total_cmp(&b.elevation))
        .unwrap()
        .0;
    let mut connected = vec![false; AREA];
    connected[peak] = true;
    let mut queue = VecDeque::from([peak]);
    while let Some(index) = queue.pop_front() {
        for next in neighbors(index) {
            if tiles[next].walkable() && !connected[next] {
                connected[next] = true;
                queue.push_back(next);
            }
        }
    }
    for (tile, connected) in tiles.iter_mut().zip(connected) {
        if !connected {
            *tile = Tile {
                biome: Biome::Ocean,
                elevation: tile.elevation.min(-0.01),
                spring: false,
                food_capacity: 0.0,
                timber: false,
                stone: false,
            };
        }
    }

    let mut springs = vec![peak];
    for _ in 0..17 {
        let spring = (0..AREA)
            .filter(|&index| {
                (0.13..0.69).contains(&tiles[index].elevation) && tiles[index].walkable()
            })
            .max_by_key(|&index| {
                springs
                    .iter()
                    .map(|&spring| distance(index, spring))
                    .min()
                    .unwrap()
            })
            .unwrap();
        springs.push(spring);
    }
    for index in springs {
        tiles[index].spring = true;
    }
    tiles
}
