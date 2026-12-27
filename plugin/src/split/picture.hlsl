// Puts one player's picture into their part of the window. compile.py turns this into picture.vs and picture.ps.

Texture2D picture : register(t0);
SamplerState smooth : register(s0);

struct Corner {
    float4 at : SV_Position;
    float2 from : TEXCOORD0;
};

// One triangle that's bigger than the player's part of the window, without anything to load.
Corner corner(uint n : SV_VertexID) {
    Corner c;
    c.from = float2((n << 1) & 2, n & 2);
    c.at = float4(c.from * float2(2, -2) + float2(-1, 1), 0, 1);
    return c;
}

float4 colour(Corner c) : SV_Target {
    return float4(picture.SampleLevel(smooth, c.from, 0).rgb, 1);
}
