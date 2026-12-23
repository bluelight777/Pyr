// The mouse's pointer drawn onto a copy of the screen (video/dupl.rs, 0.16.24): Windows' desktop
// duplication gives the screen without it. A picture in a place: its corners in the target's own
// coordinates, a pixel to a pixel.
//
// pointer.vs.dxbc and pointer.ps.dxbc are this, compiled by Windows' own compiler
// (D3DCompile, vs_4_0 and ps_4_0: scripts/compile-pointer.ps1), so nothing's compiled on anyone's PC.

cbuffer Place : register(b0)
{
    // Left, top, right, bottom, from -1 to 1.
    float4 place;
};

Texture2D<float4> pointer : register(t0);

struct Corner
{
    float4 at : SV_Position;
    float2 on : TEXCOORD0;
};

Corner corner(uint i : SV_VertexID)
{
    float2 c = float2(i & 1, i >> 1);
    uint w, h;
    pointer.GetDimensions(w, h);
    Corner v;
    v.at = float4(lerp(place.x, place.z, c.x), lerp(place.y, place.w, c.y), 0, 1);
    v.on = c * float2(w, h);
    return v;
}

float4 color(Corner v) : SV_Target
{
    return pointer.Load(int3(v.on, 0));
}
