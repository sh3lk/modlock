//! surface traces local map surfaces around a moving body and measures each
//! flat surface into a bounded rectangle so a server-traced physics step can
//! send stable local geometry to a predicting client ahead of contact.

use crate::bits::Layers;
use crate::generated::{trace, TraceOptions, Vector};

/// Surface is a measured flat rectangle on a solid map surface.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surface {
    /// normal is the surface's unit normal.
    pub normal: Vector,
    /// distance is the plane distance from the origin along normal.
    pub distance: f64,
    /// centre is the rectangle's centre in world coordinates.
    pub centre: Vector,
    /// half holds the rectangle's half-extents along plane_axes(normal)'s u
    /// and v axes.
    pub half: [f64; 2],
}

/// SurfaceRayHit is where a ray met a solid surface and its unit normal.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurfaceRayHit {
    /// position is where the ray hit the surface.
    pub position: Vector,
    /// normal is the surface normal at position.
    pub normal: Vector,
}

/// SurfaceRay casts a ray from one point to another, returning None when clear
/// or starting inside solid.
pub type SurfaceRay = Box<dyn FnMut(Vector, Vector) -> Option<SurfaceRayHit>>;

/// SurfaceRayOptions configures world_ray's collision layers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SurfaceRayOptions {
    /// layers to collide with; defaults to Layers::SOLID.
    pub layers: u64,
    /// layers to exclude; defaults to Layers::PLAYER | Layers::NPC.
    pub exclude: u64,
}

impl Default for SurfaceRayOptions {
    fn default() -> Self {
        Self {
            layers: Layers::SOLID,
            exclude: Layers::PLAYER | Layers::NPC,
        }
    }
}

/// NearestSurfaceOptions configures nearest_surface.
pub struct NearestSurfaceOptions {
    /// layers to collide with when using world_ray.
    pub layers: u64,
    /// layers to exclude when using world_ray.
    pub exclude: u64,
    /// ray overrides the game trace, for tests.
    pub ray: Option<SurfaceRay>,
}

impl Default for NearestSurfaceOptions {
    fn default() -> Self {
        let ray = SurfaceRayOptions::default();
        Self {
            layers: ray.layers,
            exclude: ray.exclude,
            ray: None,
        }
    }
}

/// SurfaceTrackerOptions configures SurfaceTracker.
pub struct SurfaceTrackerOptions {
    /// layers to collide with when using world_ray.
    pub layers: u64,
    /// layers to exclude when using world_ray.
    pub exclude: u64,
    /// ray overrides the game trace, for tests.
    pub ray: Option<SurfaceRay>,
    /// max_surfaces is the most rectangles held at once (default 6).
    pub max_surfaces: usize,
    /// lookahead is how many seconds of motion the fan rays reach (default 0.5).
    pub lookahead: f64,
    /// near is the minimum reach past radius even at rest, in units (default 40).
    pub near: f64,
    /// fan_angle is the half-angle around velocity for the four fan rays, in
    /// radians (default 0.35).
    pub fan_angle: f64,
    /// max_half is the largest half-extent measured from a hit, in units
    /// (default 4096).
    pub max_half: f64,
    /// probe_first is the first probe step from a hit, in units (default 32).
    pub probe_first: f64,
    /// probe_resolution is the finest edge resolution, in units (default 16).
    pub probe_resolution: f64,
    /// probe_lift is how far off the plane each probe ray starts and ends
    /// (default 8).
    pub probe_lift: f64,
    /// measures_per_frame caps new surfaces measured in one prepare() call
    /// (default 2).
    pub measures_per_frame: usize,
    /// hit_slack is how far past a held rectangle's edge a hit still counts as
    /// it (default 4).
    pub hit_slack: f64,
    /// normalize_normal maps a traced normal to the unit normal stored on each
    /// surface.
    pub normalize_normal: Option<Box<dyn FnMut(Vector) -> Vector>>,
}

impl Default for SurfaceTrackerOptions {
    fn default() -> Self {
        let ray = SurfaceRayOptions::default();
        Self {
            layers: ray.layers,
            exclude: ray.exclude,
            ray: None,
            max_surfaces: 6,
            lookahead: 0.5,
            near: 40.0,
            fan_angle: 0.35,
            max_half: 4096.0,
            probe_first: 32.0,
            probe_resolution: 16.0,
            probe_lift: 8.0,
            measures_per_frame: 2,
            hit_slack: 4.0,
            normalize_normal: None,
        }
    }
}

/// PlaneAxes holds the in-plane unit axes u and v returned by [`plane_axes`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlaneAxes {
    /// u is horizontal unless the plane is nearly level, where it aligns with
    /// world +x.
    pub u: Vector,
    /// v is normal x u.
    pub v: Vector,
}

/// AXES are the six cardinal directions traced around the moving body.
const AXES: [Vector; 6] = [
    Vector::new(1.0, 0.0, 0.0),
    Vector::new(-1.0, 0.0, 0.0),
    Vector::new(0.0, 1.0, 0.0),
    Vector::new(0.0, -1.0, 0.0),
    Vector::new(0.0, 0.0, 1.0),
    Vector::new(0.0, 0.0, -1.0),
];

/// proximity_dirs returns the 14 ray directions used by nearest_surface: six
/// cardinal axes and eight unit cube corners.
fn proximity_dirs() -> [Vector; 14] {
    let inv = 1.0 / 3.0_f64.sqrt();
    [
        AXES[0],
        AXES[1],
        AXES[2],
        AXES[3],
        AXES[4],
        AXES[5],
        Vector::new(-inv, -inv, -inv),
        Vector::new(-inv, -inv, inv),
        Vector::new(-inv, inv, -inv),
        Vector::new(-inv, inv, inv),
        Vector::new(inv, -inv, -inv),
        Vector::new(inv, -inv, inv),
        Vector::new(inv, inv, -inv),
        Vector::new(inv, inv, inv),
    ]
}

/// cross returns the 3D cross product of a and b.
fn cross(a: Vector, b: Vector) -> Vector {
    Vector::new(
        a.y * b.z - a.z * b.y,
        a.z * b.x - a.x * b.z,
        a.x * b.y - a.y * b.x,
    )
}

/// normalize_or_keep scales a to unit length when its length exceeds 1e-9, and
/// otherwise keeps a unchanged.
fn normalize_or_keep(a: Vector) -> Vector {
    let len = a.length();
    if len > 1e-9 {
        a * (1.0 / len)
    } else {
        a
    }
}

/// coplanar reports whether two oriented planes match within angular and
/// distance tolerances.
fn coplanar(n: Vector, d: f64, m: Vector, e: f64) -> bool {
    n.dot(m) >= 0.9995 && (d - e).abs() < 0.5
}

/// world_ray returns a SurfaceRay backed by Modlock's trace host call.
pub fn world_ray(options: SurfaceRayOptions) -> SurfaceRay {
    Box::new(move |from, to| {
        let hit = trace(&TraceOptions {
            start: from,
            end: to,
            layers: Some(options.layers),
            exclude: Some(options.exclude),
            ..TraceOptions::default()
        })?;
        if hit.start_solid {
            return None;
        }
        Some(SurfaceRayHit {
            position: hit.position,
            normal: hit.normal,
        })
    })
}

/// plane_axes returns the in-plane unit axes u and v for a plane with unit
/// normal: u is horizontal unless the plane is nearly level, where it aligns
/// with world +x.
pub fn plane_axes(normal: Vector) -> PlaneAxes {
    let reference = if normal.z.abs() < 0.9 {
        Vector::new(0.0, 0.0, 1.0)
    } else {
        Vector::new(0.0, 1.0, 0.0)
    };
    let u = normalize_or_keep(cross(reference, normal));
    let v = cross(normal, u);
    PlaneAxes { u, v }
}

/// Offsets holds signed plane offset and clamped in-plane edge excesses.
struct Offsets {
    normal: f64,
    u: f64,
    v: f64,
}

/// surface_offsets computes point's signed normal distance and excess past
/// surface's u and v half-extents.
fn surface_offsets(surface: &Surface, point: Vector) -> Offsets {
    let axes = plane_axes(surface.normal);
    let away = point - surface.centre;
    Offsets {
        normal: point.dot(surface.normal) - surface.distance,
        u: (away.dot(axes.u).abs() - surface.half[0]).max(0.0),
        v: (away.dot(axes.v).abs() - surface.half[1]).max(0.0),
    }
}

/// surface_distance is the shortest distance in units from point to surface.
pub fn surface_distance(surface: &Surface, point: Vector) -> f64 {
    let o = surface_offsets(surface, point);
    (o.normal * o.normal + o.u * o.u + o.v * o.v).sqrt()
}

/// nearest_surface casts fourteen rays (six axes and eight corners) from point
/// up to range units and returns the nearest solid surface distance, or None
/// when clear.
pub fn nearest_surface(from: Vector, range: f64, options: NearestSurfaceOptions) -> Option<f64> {
    let mut ray = options.ray.unwrap_or_else(|| {
        world_ray(SurfaceRayOptions {
            layers: options.layers,
            exclude: options.exclude,
        })
    });
    let mut best: Option<f64> = None;
    for dir in proximity_dirs() {
        let Some(hit) = ray(from, from + dir * range) else {
            continue;
        };
        let distance = hit.position.distance(from);
        if distance < range - 0.01 && best.is_none_or(|current| distance < current) {
            best = Some(distance);
        }
    }
    best
}

/// Hit pairs a ray hit with its distance from the trace origin.
struct Hit {
    position: Vector,
    normal: Vector,
    distance: f64,
}

/// fan returns dir and four directions tilted by angle along an orthonormal
/// basis around dir.
fn fan(dir: Vector, angle: f64) -> [Vector; 5] {
    let reference = if dir.z.abs() < 0.9 {
        Vector::new(0.0, 0.0, 1.0)
    } else {
        Vector::new(1.0, 0.0, 0.0)
    };
    let a = normalize_or_keep(cross(dir, reference));
    let b = cross(dir, a);
    let (s, c) = angle.sin_cos();
    let tilt = |side: Vector, sign: f64| dir * c + side * (s * sign);
    [
        dir,
        tilt(a, 1.0),
        tilt(a, -1.0),
        tilt(b, 1.0),
        tilt(b, -1.0),
    ]
}

/// SurfaceTracker maintains a bounded set of measured flat surface rectangles
/// around a moving body so a server-traced physics step can send stable local
/// geometry to a predicting client ahead of contact.
pub struct SurfaceTracker {
    surfaces: Vec<Surface>,
    /// traces counts rays cast since the caller last cleared this counter.
    pub traces: usize,
    ray: SurfaceRay,
    max_surfaces: usize,
    lookahead: f64,
    near: f64,
    fan_angle: f64,
    max_half: f64,
    probe_first: f64,
    probe_resolution: f64,
    probe_lift: f64,
    measures_per_frame: usize,
    hit_slack: f64,
    normalize_normal: Box<dyn FnMut(Vector) -> Vector>,
}

impl SurfaceTracker {
    /// new constructs a SurfaceTracker with options.
    pub fn new(options: SurfaceTrackerOptions) -> Self {
        let ray = options.ray.unwrap_or_else(|| {
            world_ray(SurfaceRayOptions {
                layers: options.layers,
                exclude: options.exclude,
            })
        });
        let normalize_normal = options
            .normalize_normal
            .unwrap_or_else(|| Box::new(normalize_or_keep));
        Self {
            surfaces: Vec::new(),
            traces: 0,
            ray,
            max_surfaces: options.max_surfaces,
            lookahead: options.lookahead,
            near: options.near,
            fan_angle: options.fan_angle,
            max_half: options.max_half,
            probe_first: options.probe_first,
            probe_resolution: options.probe_resolution,
            probe_lift: options.probe_lift,
            measures_per_frame: options.measures_per_frame,
            hit_slack: options.hit_slack,
            normalize_normal,
        }
    }

    /// surfaces returns the measured surfaces currently held, at most
    /// max_surfaces.
    pub fn surfaces(&self) -> &[Surface] {
        &self.surfaces
    }

    /// clear forgets every held surface (for example after a teleport).
    pub fn clear(&mut self) {
        self.surfaces.clear();
    }

    /// prepare casts this frame's lookahead fan and six axis rays around
    /// center, measures up to measures_per_frame newly seen surfaces into
    /// rectangles, and returns true if surfaces changed.
    pub fn prepare(&mut self, center: Vector, velocity: Vector, radius: f64) -> bool {
        let speed = velocity.length();
        let reach = speed * self.lookahead;
        let mut hits = Vec::new();
        if speed > 1e-6 {
            let dir = velocity * (1.0 / speed);
            for d in fan(dir, self.fan_angle) {
                self.cast(&mut hits, center, d, radius + reach + self.near);
            }
        }
        for axis in AXES {
            self.cast(&mut hits, center, axis, radius + self.near + reach * 0.25);
        }
        hits.sort_by(|a, b| a.distance.total_cmp(&b.distance));

        let mut measured = 0;
        let mut changed = false;
        for hit in &hits {
            if measured >= self.measures_per_frame {
                break;
            }
            if self.any_holds_hit(hit) {
                continue;
            }
            let Some(slot) = self.slot_for(center, hit.distance) else {
                continue;
            };
            measured += 1;
            let surface = self.measure(hit);
            if slot == self.surfaces.len() {
                self.surfaces.push(surface);
            } else {
                self.surfaces[slot] = surface;
            }
            changed = true;
        }
        changed
    }

    /// any_holds_hit reports whether any currently held surface already covers
    /// hit within hit_slack.
    fn any_holds_hit(&mut self, hit: &Hit) -> bool {
        let n = (self.normalize_normal)(hit.normal);
        let d = hit.position.dot(n);
        for surface in &self.surfaces {
            if !coplanar(surface.normal, surface.distance, n, d) {
                continue;
            }
            let o = surface_offsets(surface, hit.position);
            if o.u <= self.hit_slack && o.v <= self.hit_slack {
                return true;
            }
        }
        false
    }

    /// slot_for picks a free slot, or the farthest held surface strictly
    /// farther from center than distance.
    fn slot_for(&self, center: Vector, distance: f64) -> Option<usize> {
        if self.surfaces.len() < self.max_surfaces {
            return Some(self.surfaces.len());
        }
        let mut slot = None;
        let mut farthest = distance;
        for (i, surface) in self.surfaces.iter().enumerate() {
            let d = surface_distance(surface, center);
            if d > farthest {
                farthest = d;
                slot = Some(i);
            }
        }
        slot
    }

    /// measure probes outward along all four in-plane directions from hit and
    /// centers the rectangle on the measured span.
    fn measure(&mut self, hit: &Hit) -> Surface {
        let n = (self.normalize_normal)(hit.normal);
        let d = hit.position.dot(n);
        let axes = plane_axes(n);
        let u_plus = self.extent(hit.position, n, d, axes.u);
        let u_minus = self.extent(hit.position, n, d, -axes.u);
        let v_plus = self.extent(hit.position, n, d, axes.v);
        let v_minus = self.extent(hit.position, n, d, -axes.v);

        let du = (u_plus - u_minus) * 0.5;
        let dv = (v_plus - v_minus) * 0.5;
        Surface {
            normal: n,
            distance: d,
            centre: hit.position + axes.u * du + axes.v * dv,
            half: [(u_plus + u_minus) * 0.5, (v_plus + v_minus) * 0.5],
        }
    }

    /// extent finds how far the surface continues from point along dir by
    /// exponential stepping followed by bounded binary search.
    fn extent(&mut self, point: Vector, n: Vector, d: f64, dir: Vector) -> f64 {
        let mut good = 0.0;
        let mut bad = 0.0;
        let mut step = self.probe_first;
        while step <= self.max_half && bad == 0.0 {
            if self.probe_on(point, n, d, dir, step) {
                good = step;
            } else {
                bad = step;
            }
            step *= 2.0;
        }
        if bad == 0.0 {
            return good;
        }

        // Refine the edge with probe_resolution near the hit and 12.5%
        // relative tolerance on wide surfaces so large walls cap binary
        // search at a few steps.
        let tol = self.probe_resolution.max(good * 0.125);
        while bad - good > tol {
            let mid = (good + bad) * 0.5;
            if self.probe_on(point, n, d, dir, mid) {
                good = mid;
            } else {
                bad = mid;
            }
        }
        good
    }

    /// probe_on tests whether the plane continues at distance s along dir.
    fn probe_on(&mut self, point: Vector, n: Vector, d: f64, dir: Vector, s: f64) -> bool {
        let q = point + dir * s;
        let lift = n * self.probe_lift;
        self.traces += 1;
        let Some(hit) = (self.ray)(q + lift, q - lift) else {
            return false;
        };
        let m = (self.normalize_normal)(hit.normal);
        coplanar(n, d, m, hit.position.dot(m))
    }

    /// cast traces one ray and records any hit with its distance from from.
    fn cast(&mut self, hits: &mut Vec<Hit>, from: Vector, dir: Vector, length: f64) {
        self.traces += 1;
        if let Some(hit) = (self.ray)(from, from + dir * length) {
            hits.push(Hit {
                position: hit.position,
                normal: hit.normal,
                distance: hit.position.distance(from),
            });
        }
    }
}
