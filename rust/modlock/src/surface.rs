//! surface traces local map surfaces around a moving body and measures each
//! flat surface into a bounded rectangle so a server-traced physics step can
//! send stable local geometry to a predicting client ahead of contact.
//!
//! Measuring probes a surface along four lines from the hit, so a hole or a gap
//! that falls between two probes is covered by the rectangle. Every frame the
//! tracker checks its held rectangles against the rays it has already cast: a
//! ray that crosses a rectangle where no surface is (confirmed by one short
//! probe there) proves the rectangle covers air, and the tracker cuts it back
//! to the surface's real edge on the side of a point known to be on it. The air
//! points are kept, so a rectangle measured later on that plane is cut too.

use crate::bits::Layers;
use crate::generated::{trace, TraceOptions, TraceResult, Vector};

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
    /// trims_per_frame caps held rectangles cut back to an edge in one
    /// prepare() call (default 2).
    pub trims_per_frame: usize,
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
            trims_per_frame: 2,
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
        let Some(TraceResult::Hit(hit)) = trace(&TraceOptions {
            start: from,
            end: to,
            layers: Some(options.layers),
            exclude: Some(options.exclude),
            ..TraceOptions::default()
        }) else {
            return None;
        };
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
#[derive(Clone, Copy)]
struct Hit {
    position: Vector,
    normal: Vector,
    distance: f64,
}

/// Cast is one ray of a frame: its start, unit direction, length and hit.
#[derive(Clone, Copy)]
struct Cast {
    from: Vector,
    dir: Vector,
    length: f64,
    hit: Option<Hit>,
}

/// Air is a point on a plane where a ray and a probe found no surface.
#[derive(Clone, Copy)]
struct Air {
    point: Vector,
    normal: Vector,
    distance: f64,
}

/// Held is a surface and a point known to lie on it (a hit or a probe).
#[derive(Clone, Copy)]
struct Held {
    surface: Surface,
    anchor: Vector,
}

/// MAX_AIR is how many air points the tracker remembers.
const MAX_AIR: usize = 32;

/// TRIM_RESOLUTION is how finely a cut finds the surface's edge, in units:
/// fine enough that a gap narrower than the body stays closed to it.
const TRIM_RESOLUTION: f64 = 1.0;

/// GRAZE is the least |cos| between a ray and a normal for a crossing.
const GRAZE: f64 = 0.05;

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
    trims_per_frame: usize,
    normalize_normal: Box<dyn FnMut(Vector) -> Vector>,
    /// anchors[i] is a point known to lie on surfaces[i].
    anchors: Vec<Vector>,
    /// air is the points found clear on a plane, newest last.
    air: Vec<Air>,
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
            trims_per_frame: options.trims_per_frame,
            normalize_normal,
            anchors: Vec::new(),
            air: Vec::new(),
        }
    }

    /// surfaces returns the measured surfaces currently held, at most
    /// max_surfaces.
    pub fn surfaces(&self) -> &[Surface] {
        &self.surfaces
    }

    /// clear forgets every held surface and air point (for example after a
    /// teleport).
    pub fn clear(&mut self) {
        self.surfaces.clear();
        self.anchors.clear();
        self.air.clear();
    }

    /// prepare casts this frame's lookahead fan and six axis rays around
    /// center, cuts back up to trims_per_frame held rectangles that a ray
    /// proved cover air, measures up to measures_per_frame newly seen surfaces
    /// into rectangles, and returns true if surfaces changed.
    pub fn prepare(&mut self, center: Vector, velocity: Vector, radius: f64) -> bool {
        let speed = velocity.length();
        let reach = speed * self.lookahead;
        let mut casts = Vec::with_capacity(11);
        if speed > 1e-6 {
            let dir = velocity * (1.0 / speed);
            for d in fan(dir, self.fan_angle) {
                casts.push(self.cast(center, d, radius + reach + self.near));
            }
        }
        for axis in AXES {
            casts.push(self.cast(center, axis, radius + self.near + reach * 0.25));
        }

        // Cut back the held rectangles a ray crossed where there is no surface.
        let mut changed = self.trim_held(&casts);

        // Measure the nearest unseen surfaces up to measures_per_frame.
        let mut hits: Vec<Hit> = casts.iter().filter_map(|c| c.hit).collect();
        hits.sort_by(|a, b| a.distance.total_cmp(&b.distance));

        let mut measured = 0;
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
            let Some(held) = self.cut_by_air(Held {
                surface,
                anchor: hit.position,
            }) else {
                continue;
            };
            self.hold(slot, Some(held));
            changed = true;
        }
        changed
    }

    /// trim_held checks each held rectangle against this frame's rays. Where a
    /// ray crossed a rectangle's front face inside it and went on past without
    /// meeting anything there, one short probe across the plane at the crossing
    /// confirms the air (a ray that starts inside solid also returns no hit),
    /// and the rectangle is cut back to the surface's edge, or dropped.
    fn trim_held(&mut self, casts: &[Cast]) -> bool {
        let mut checks = 0;
        let mut changed = false;
        for c in casts {
            let mut i = 0;
            while i < self.surfaces.len() {
                if checks >= self.trims_per_frame {
                    return changed;
                }
                let s = self.surfaces[i];
                let Some(p) = self.crossing(c, &s) else {
                    i += 1;
                    continue;
                };
                checks += 1;
                if self.on_surface(p, s.normal, s.distance) {
                    i += 1;
                    continue;
                }
                self.remember(Air {
                    point: p,
                    normal: s.normal,
                    distance: s.distance,
                });
                let anchor = self.anchors.get(i).copied().unwrap_or(s.centre);
                let held = self.cut_by_air(Held { surface: s, anchor });
                let dropped = held.is_none();
                self.hold(i, held);
                if !dropped {
                    i += 1;
                }
                changed = true;
            }
        }
        changed
    }

    /// hold replaces slot i (or appends at surfaces.len()) with held, or drops
    /// slot i when held is None.
    fn hold(&mut self, i: usize, held: Option<Held>) {
        if let Some(held) = held {
            if i == self.surfaces.len() {
                self.surfaces.push(held.surface);
                self.anchors.push(held.anchor);
            } else {
                self.surfaces[i] = held.surface;
                self.anchors[i] = held.anchor;
            }
        } else {
            self.surfaces.remove(i);
            self.anchors.remove(i);
        }
    }

    /// crossing is where a ray passed through a surface's rectangle from its
    /// front without meeting anything there, or None. A hit within hit_slack
    /// of the plane (along the ray) counts as meeting it.
    fn crossing(&self, c: &Cast, s: &Surface) -> Option<Vector> {
        // Find where the ray reaches the plane from its front, within its
        // length.
        let cos = c.dir.dot(s.normal);
        if cos > -GRAZE {
            return None;
        }
        let height = c.from.dot(s.normal) - s.distance;
        if height <= 0.0 {
            return None;
        }
        let t = height / -cos;
        if t > c.length {
            return None;
        }

        // A hit at the plane or before it means the surface is there.
        if let Some(hit) = c.hit {
            if hit.distance <= t + self.hit_slack / -cos {
                return None;
            }
        }

        // Count the crossing only inside the rectangle.
        let p = c.from + c.dir * t;
        let o = surface_offsets(s, p);
        (o.u <= 0.0 && o.v <= 0.0).then_some(p)
    }

    /// remember keeps an air point, forgetting the oldest past MAX_AIR.
    fn remember(&mut self, a: Air) {
        self.air.push(a);
        if self.air.len() > MAX_AIR {
            self.air.remove(0);
        }
    }

    /// cut_by_air cuts a held surface back until it covers none of the
    /// remembered air points on its plane; None when nothing of it is left.
    fn cut_by_air(&mut self, held: Held) -> Option<Held> {
        let mut h = held;
        for i in 0..self.air.len() {
            let a = self.air[i];
            let s = h.surface;
            if !coplanar(s.normal, s.distance, a.normal, a.distance) {
                continue;
            }
            let o = surface_offsets(&s, a.point);
            if o.u > 0.0 || o.v > 0.0 {
                continue;
            }
            h = self.cut(h, a.point)?;
        }
        Some(h)
    }

    /// cut returns held cut back so it no longer covers the air point p: along
    /// u or along v, whichever edge lies nearer p (the surface beside the air
    /// is what a body passing there meets), at the surface's real edge between
    /// p and the anchor's side, found by probing from p toward that side. The
    /// anchor moves to the edge when the cut leaves it outside. None when
    /// neither cut leaves any surface.
    fn cut(&mut self, held: Held, p: Vector) -> Option<Held> {
        // Place p and the anchor on the rectangle's own axes.
        let s = held.surface;
        let axes = plane_axes(s.normal);
        let axes = [axes.u, axes.v];
        let local = |q: Vector| {
            let away = q - s.centre;
            [away.dot(axes[0]), away.dot(axes[1])]
        };
        let at = local(p);
        let anchor_at = local(held.anchor);

        // Try a cut along each axis; keep the one whose edge lies nearest p.
        let mut best: Option<(Held, f64, f64)> = None;
        for k in [0usize, 1] {
            // Find the surface's edge from p toward the anchor's side.
            let toward = anchor_at[k] - at[k];
            if toward.abs() < self.probe_resolution {
                continue;
            }
            let sign = if toward > 0.0 { 1.0 } else { -1.0 };
            let dir = axes[k] * sign;
            let span = s.half[k] - at[k] * sign;
            let Some(edge) = self.edge_from(p, s.normal, s.distance, dir, span) else {
                continue;
            };

            // Keep the side from the edge to the far bound, away from p.
            let (lo, hi) = if sign > 0.0 {
                (at[k] + edge, s.half[k])
            } else {
                (-s.half[k], at[k] - edge)
            };
            if hi - lo <= 0.0 {
                continue;
            }
            let mid = (lo + hi) * 0.5;
            let kept = (hi - lo) * 0.5;
            let half = if k == 0 {
                [kept, s.half[1]]
            } else {
                [s.half[0], kept]
            };
            let area = half[0] * half[1];
            if let Some((_, best_edge, best_area)) = best {
                if best_edge < edge || (best_edge == edge && best_area >= area) {
                    continue;
                }
            }
            let surface = Surface {
                normal: s.normal,
                distance: s.distance,
                centre: s.centre + axes[k] * mid,
                half,
            };
            let anchor = if anchor_at[k] >= lo && anchor_at[k] <= hi {
                held.anchor
            } else {
                p + dir * edge
            };
            best = Some((Held { surface, anchor }, edge, area));
        }
        best.map(|(held, _, _)| held)
    }

    /// edge_from is how far from the air point p along dir the surface starts:
    /// stepping out by powers of two from probe_resolution up to span, then
    /// refined to TRIM_RESOLUTION, always ending on a probe that found the
    /// surface; None when no probe within span finds it.
    fn edge_from(&mut self, p: Vector, n: Vector, d: f64, dir: Vector, span: f64) -> Option<f64> {
        // Step out until a probe finds the surface.
        if span.is_nan() || span < TRIM_RESOLUTION {
            return None;
        }
        let mut off = 0.0;
        let mut on = 0.0;
        let mut s = self.probe_resolution;
        while on == 0.0 {
            let step = s.min(span);
            if self.on_surface(p + dir * step, n, d) {
                on = step;
            } else if step >= span {
                return None;
            } else {
                off = step;
            }
            s *= 2.0;
        }

        // Halve the gap between the last miss and the first find.
        while on - off > TRIM_RESOLUTION {
            let mid = (on + off) * 0.5;
            if self.on_surface(p + dir * mid, n, d) {
                on = mid;
            } else {
                off = mid;
            }
        }
        Some(on)
    }

    /// on_surface reports whether a short ray across the plane at q meets it.
    fn on_surface(&mut self, q: Vector, n: Vector, d: f64) -> bool {
        let lift = n * self.probe_lift;
        self.traces += 1;
        let Some(hit) = (self.ray)(q + lift, q - lift) else {
            return false;
        };
        let m = (self.normalize_normal)(hit.normal);
        coplanar(n, d, m, hit.position.dot(m))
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
            if self.on_surface(point + dir * step, n, d) {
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
            if self.on_surface(point + dir * mid, n, d) {
                good = mid;
            } else {
                bad = mid;
            }
        }
        good
    }

    /// cast traces one ray and records its geometry and any hit with distance
    /// from from.
    fn cast(&mut self, from: Vector, dir: Vector, length: f64) -> Cast {
        self.traces += 1;
        let hit = (self.ray)(from, from + dir * length).map(|hit| Hit {
            position: hit.position,
            normal: hit.normal,
            distance: hit.position.distance(from),
        });
        Cast {
            from,
            dir,
            length,
            hit,
        }
    }
}
