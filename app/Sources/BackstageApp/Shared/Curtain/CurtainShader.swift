enum CurtainShader {
  static let vertex = "curtainCorners"
  static let fragment = "curtainCloth"
  static let source = """
    #include <metal_stdlib>
    using namespace metal;

    struct Hanging {
      float2 size;
      float top;
      float hem;
      float3 drawn;
      float time;
      float pleats;
    };

    vertex float4 curtainCorners(uint corner [[vertex_id]]) {
      float2 at = float2(corner == 1 ? 3.0 : -1.0, corner == 2 ? 3.0 : -1.0);
      return float4(at, 0.0, 1.0);
    }

    fragment float4 curtainCloth(float4 place [[position]], constant Hanging &cloth [[buffer(0)]]) {
      float2 at = place.xy / cloth.size;
      float y = at.y;
      float x = min(at.x, 1.0 - at.x) * 2.0;
      float side = at.x < 0.5 ? 0.0 : 1.0;

      float above = clamp(1.0 - y / 0.6, 0.0, 1.0);
      float below = smoothstep(0.6, 1.0, y);
      float rest = mix(mix(cloth.drawn.y, cloth.drawn.x, pow(above, 0.62)), cloth.drawn.z, below);
      float open = max(0.0, mix(cloth.top, cloth.hem, y * y));
      float sway = sin(cloth.time * 0.7 + y * 4.0 + side * 2.0) * 0.006 * y;
      float edge = mix(1.012, rest, open) + sway * min(1.0, open * 4.0);
      if (edge <= 0.001) return float4(0.0);

      float along = x / edge;
      float uneven = along + 0.035 * sin(along * 9.0 + side * 1.3) + 0.018 * sin(along * 23.0 + 2.0 + side);
      float turn = uneven * cloth.pleats * 6.2832 + sin(y * 2.6 + along * 7.0 + cloth.time * 0.45 + side) * 0.7;
      float wave = sin(turn);
      float small = sin(turn * 2.3 + 1.7);
      float ridge = pow(0.5 + 0.5 * wave, 1.4);
      float light = 1.04 - (0.68 - 0.64 * ridge - 0.06 * small) + 0.1 * pow(ridge, 7.0);
      light *= 1.0 - 0.3 * exp(-pow((y - 0.6) * 11.0, 2.0)) * max(0.0, cloth.drawn.x - cloth.drawn.y) * 2.0 * open;

      float3 high = float3(0.831, 0.227, 0.275);
      float3 middle = float3(0.698, 0.110, 0.192);
      float3 low = float3(0.525, 0.059, 0.133);
      float3 colour = y < 0.55 ? mix(high, middle, y / 0.55) : mix(middle, low, (y - 0.55) / 0.45);
      colour *= light;

      float soft = 1.5 / (cloth.size.x * 0.5 * edge);
      float cover = 1.0 - smoothstep(1.0 - soft, 1.0 + soft, along);
      float shade = 0.5 * exp(-max(0.0, x - edge) * 22.0) * smoothstep(0.0, 0.06, open) * smoothstep(0.0, 0.03, edge);
      return float4(colour * cover, cover + (1.0 - cover) * shade);
    }
    """
}
