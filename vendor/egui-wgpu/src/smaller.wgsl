// A video's picture made as small as it's shown (Pyr 0.17.3). Drawn straight from the whole one, each pixel would be the four
// nearest to its middle and nothing of what's between them: letters fall apart, and fine lines flicker as they move.

@group(0) @binding(0) var picture: texture_2d<f32>;
// Which way it's made smaller (1, 0: across; 0, 1: down), and how many of its pixels go into one that way.
@group(0) @binding(1) var<uniform> way: vec4<f32>;

// One triangle over all of it.
@vertex
fn all_of_it(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let corner = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(corner * 2.0 - 1.0, 0.0, 1.0);
}

fn pixel(p: vec2<i32>) -> vec3<f32> {
    let last = vec2<i32>(textureDimensions(picture)) - vec2<i32>(1);
    return textureLoad(picture, clamp(p, vec2<i32>(0), last), 0).rgb;
}

// Half as big both ways: four into one.
@fragment
fn halved(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<i32>(at.xy) * 2;
    let four = pixel(p) + pixel(p + vec2<i32>(1, 0)) + pixel(p + vec2<i32>(0, 1)) + pixel(p + vec2<i32>(1, 1));
    return vec4<f32>(four / 4.0, 1.0);
}

// How much of a pixel there is in one whose middle's that far off (Catmull's and Rom's: sharp, and it adds up to one).
fn counts(far: f32) -> f32 {
    let t = abs(far);
    if (t >= 2.0) {
        return 0.0;
    }
    if (t >= 1.0) {
        return ((-0.5 * t + 2.5) * t - 4.0) * t + 2.0;
    }
    return (1.5 * t - 2.5) * t * t + 1.0;
}

// `way.z` into one, that way; the other way it's a pixel for a pixel.
@fragment
fn smaller(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let along = vec2<i32>(way.xy);
    let beside = vec2<i32>(at.xy) * (vec2<i32>(1) - along);
    let middle = dot(at.xy, way.xy) * way.z - 0.5;
    let wide = max(way.z, 1.0);
    let end = i32(floor(middle + 2.0 * wide));
    var all = vec3<f32>(0.0);
    var much = 0.0;
    for (var i = i32(ceil(middle - 2.0 * wide)); i <= end; i = i + 1) {
        let k = counts((f32(i) - middle) / wide);
        all = all + k * pixel(beside + along * i);
        much = much + k;
    }
    return vec4<f32>(clamp(all / much, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
