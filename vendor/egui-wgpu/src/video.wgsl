// A picture from a video's planes (Pyr 0.16.24): BT.601, limited range, each color for its four
// pixels, as the processor worked it out before (the yuv crate's yuv420_to_rgba).

@group(0) @binding(0) var brightness: texture_2d<f32>;
@group(0) @binding(1) var blue: texture_2d<f32>;
@group(0) @binding(2) var red: texture_2d<f32>;

// One triangle over all of it.
@vertex
fn all_of_it(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let corner = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(corner * 2.0 - 1.0, 0.0, 1.0);
}

@fragment
fn its_color(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<i32>(at.xy);
    let y = 1.16438356 * (textureLoad(brightness, p, 0).r * 255.0 - 16.0);
    let u = textureLoad(blue, p / 2, 0).r * 255.0 - 128.0;
    let v = textureLoad(red, p / 2, 0).r * 255.0 - 128.0;
    let rgb = vec3<f32>(
        y + 1.59602679 * v,
        y - 0.81296764 * v - 0.39176229 * u,
        y + 2.01723214 * u,
    );
    return vec4<f32>(clamp(rgb / 255.0, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
