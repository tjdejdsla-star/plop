// 물방울과 말풍선의 그림. 자리와 모양은 Engine 이 정하고, 여기서는 겉면을 찾아 빛깔을 입힌다.
// 길이는 엔진 단위, y 는 아래, z 는 화면 속이 양수. 나오는 색은 알파를 미리 곱한 색이다.
#include <metal_stdlib>
using namespace metal;

constant float2 lightWay = float2(-0.552, -0.834);   // 빛은 왼쪽 위에서 온다
constant float clarity = 0.6;                        // 클수록 물의 몸빛이 옅고 뒤가 맑게 비친다
constant float tileSize = 20.0;
constant uint bubbleBit = 1u << 31;

struct Ball {
    float4 place;     // 자리와 반지름
    float4 bend;      // 늘어남 셋, 옆과 이어지는 폭
};

struct Scene {
    float4 view;      // 판의 너비와 높이, 한 단위의 픽셀 수, 어두운 화면이면 1
    float4 paper;     // 바탕 색, 물결의 세기
    float4 light;     // 빛이 쏠린 만큼 x y, 기기를 기울인 만큼 x y
    float4 tip;       // 큰 물방울이 앞뒤로 기운 모양 x y, 방울 수, 뒤에 비치는 것의 수
    float4 heavy;     // 큰 물방울의 세 갈래 결
    float4 touch;     // 눌린 자리와 그 크기
    float4 bubble;    // 말풍선의 가운데와 반 크기
    float4 bubbleLook;// 둥근 정도, 퍼지기 시작한 뒤 지난 시간, 바탕 색을 덮는 정도
    Ball balls[18];
};

struct Tile { ushort2 at; uint water, shadow; };

struct Spot {
    float4 position [[position]];
    float2 at;
    uint water [[flat]], shadow [[flat]];
};

/// 물이나 그림자가 닿는 칸만 그린다.
vertex Spot waterTile(uint corner [[vertex_id]], uint i [[instance_id]], constant Scene &s [[buffer(0)]], constant Tile *tiles [[buffer(1)]]) {
    float2 at = (float2(tiles[i].at) + float2(corner & 1, corner >> 1)) * tileSize;
    float2 clip = at / s.view.xy * float2(2.0, -2.0) + float2(-1.0, 1.0);
    return { float4(clip, 0.0, 1.0), at, tiles[i].water, tiles[i].shadow };
}

// MARK: 모양

static inline float fall(float from, float to, float x) { return 1.0 - smoothstep(to, from, x); }

static inline float join(float a, float b, float width) {
    float h = saturate(0.5 + 0.5 * (b - a) / width);
    return mix(b, a, h) - width * h * (1.0 - h);
}

/// 방울 하나의 겉면까지 남은 거리. 안쪽이 음수.
static float ballGap(uint i, float3 q, constant Scene &s) {
    float4 place = s.balls[i].place, bend = s.balls[i].bend;
    float3 c = q - place.xyz;
    float far = length(c);
    if (far > place.w * 1.9 + 6.0 + bend.w * 1.3) return far - place.w * 1.5;
    float3 n = c / max(far, 1e-3), m = n * n;
    float d = bend.x * (m.x - m.y) + bend.y * 2.0 * n.x * n.y + bend.z * 1.5 * (m.z - 0.3333), wave = 0.0;
    if (i == 0) {
        d += 2.0 * n.z * dot(s.tip.xy, n.xy);
        wave = s.heavy.x * n.x * (m.x - 3.0 * m.y) + s.heavy.y * n.y * (3.0 * m.x - m.y) + dot(s.heavy.wz, n.xy) * (5.0 * m.z - 1.0);
    }
    return (far - place.w * (rsqrt(max(1.0 - 1.6 * d, 0.2)) + wave)) * 0.88;
}

/// 이어진 물 전체의 겉면까지 남은 거리.
static float gap(float3 q, uint near, constant Scene &s) {
    float d = 1e4;
    for (uint left = near; left != 0; left &= left - 1) {
        uint i = ctz(left);
        d = join(d, ballGap(i, q, s), s.balls[i].bend.w);
    }
    if (s.touch.w > 0.0) d = -join(-d, length(q - s.touch.xyz) - s.touch.w, 12.0);
    return d;
}

struct Hit {
    float3 at;
    float cover;     // 가장자리에서 0 으로 옅어진다
    float crease;    // 앞의 겉면을 스친 거리. 겹친 두 물의 테두리가 된다
};

/// 화면 앞에서 곧장 들어가며 겉면을 찾는다.
static Hit march(float2 p, uint near, constant Scene &s) {
    float front = 1e4, back = -1e4;
    for (uint left = near; left != 0; left &= left - 1) {
        uint i = ctz(left);
        float4 place = s.balls[i].place, bend = s.balls[i].bend;
        float2 c = p - place.xy;
        float stretch = dot(abs(bend.xyz), 1.0) + (i == 0 ? length(s.tip.xy) : 0.0), wave = i == 0 ? dot(abs(s.heavy), float4(1.0, 1.0, 4.0, 4.0)) + length(s.tip.xy) : 0.0;
        float around = place.w * (rsqrt(max(1.0 - 1.6 * stretch, 0.2)) + wave) + bend.w * 0.6 + 2.0, room = around * around - dot(c, c);
        if (room > 0.0) { front = min(front, place.z - sqrt(room)); back = max(back, place.z + sqrt(room)); }
    }
    Hit hit = { float3(p, front), 0.0, 1e4 };
    if (back <= front) return hit;
    float3 q = hit.at;
    float closest = 1e4, last = 1e4;
    bool isLeaving = false;
    for (int i = 0; i < 56 && q.z <= back; i++) {
        float d = gap(q, near, s);
        if (d < closest) { closest = d; hit.at = q; }
        if (d < 0.16) { hit.cover = 1.0; return hit; }
        if (d > last && !isLeaving) hit.crease = min(hit.crease, last);
        isLeaving = d > last;
        last = d;
        q.z += max(d * 0.86, 0.12);
    }
    hit.cover = saturate(1.0 - closest);
    hit.crease = 1e4;
    return hit;
}

static float3 facing(float3 q, uint near, constant Scene &s) {
    float2 e = float2(0.6, -0.6);
    return normalize(e.xyy * gap(q + e.xyy, near, s) + e.yyx * gap(q + e.yyx, near, s) + e.yxy * gap(q + e.yxy, near, s) + e.xxx * gap(q + e.xxx, near, s));
}

/// 물결의 기울기. 네 번 읽어 3차 곡선으로 잇는다. 칸이 보이지 않는다.
static float2 waveSlope(texture2d<float> waves, float2 g) {
    constexpr sampler smooth(filter::linear, address::clamp_to_edge);
    float2 size = float2(waves.get_width(), waves.get_height()), p = (g / 2.1 + 0.5) * size - 0.5, o = floor(p), f = p - o, u = 1.0 - f;
    float2 w0 = u * u * u / 6.0, w1 = (3.0 * f * f * f - 6.0 * f * f + 4.0) / 6.0, w3 = f * f * f / 6.0, w2 = 1.0 - w0 - w1 - w3;
    float2 a = w0 + w1, b = w2 + w3, low = (o - 0.5 + w1 / a) / size, high = (o + 1.5 + w3 / b) / size;
    return 4.0 * ((waves.sample(smooth, float2(low.x, low.y)).xy * a.x + waves.sample(smooth, float2(high.x, low.y)).xy * b.x) * a.y
                + (waves.sample(smooth, float2(low.x, high.y)).xy * a.x + waves.sample(smooth, float2(high.x, high.y)).xy * b.x) * b.y);
}

// MARK: 뒤에 비치는 것

typedef array<texture2d<half>, 12> Glimpses;

static float4 behind(float2 p, constant Scene &s, constant float4 *frames, Glimpses pictures) {
    constexpr sampler smooth(filter::linear, address::clamp_to_edge);
    float4 seen = 0.0;
    for (int i = 0; i < int(s.tip.w); i++) {
        float2 uv = (p - frames[i].xy) / frames[i].zw;
        if (any(uv < 0.0) || any(uv > 1.0)) continue;
        float4 c = float4(pictures[i].sample(smooth, uv, level(0)));
        seen = c + seen * (1.0 - c.a);
    }
    return seen;
}

// MARK: 물빛

/// 겉면에 비친 하늘의 밝기.
static float sky(float up, float dark) {
    float3 bright = mix(float3(0.78, 1.0, 0.42), float3(0.22, 0.92, 0.05), dark);
    return mix(bright.x, up > 0.0 ? bright.y : bright.z, abs(up));
}

/// 창 모양 반짝임과 오른쪽 아래의 작은 빛.
static float gleamAt(float2 r) {
    return fall(0.21, 0.12, abs(r.x + 0.50)) * fall(0.27, 0.16, abs(r.y + 0.64)) * 0.95 + fall(0.10, 0.03, length(r - float2(0.56, 0.62))) * 0.5;
}

/// 비친 바탕에 물의 몸빛과 테두리를 입힌다. body 는 몸빛의 진하기.
static float3 tint(float3 seen, float3 n, float edge, float body, float2 light, constant Scene &s) {
    float dark = s.view.w, nz = saturate(-n.z), rim = pow(1.0 - nz, edge), lit = dot(n.xy, light);
    float3 day = seen * (1.0 - rim * (0.20 + 0.42 * smoothstep(-0.4, 1.0, lit)));
    day = day * (1.0 - 0.07 * body * smoothstep(0.0, 0.9, lit) * (1.0 - rim)) + 0.16 * rim * smoothstep(0.1, 1.0, -lit);
    float3 night = seen + rim * (0.30 + 0.55 * smoothstep(-0.3, 1.0, lit)) + 0.22 * rim * smoothstep(0.2, 1.0, -lit)
        + body * (0.05 + 0.12 * smoothstep(-0.1, 1.0, n.y) * (1.0 - rim * 0.6) * nz + 0.06 * smoothstep(0.3, 1.0, -lit) * nz);
    return mix(day, night, dark);
}
static float3 glaze(float3 c, float3 n, float up, float body, constant Scene &s) {
    float dark = s.view.w, nz = saturate(-n.z);
    c = mix(c, sky(up, dark) * mix(s.paper.rgb, 1.0, dark), (0.02 + 0.98 * pow(1.0 - nz, 4.5)) * mix(0.35, 0.5, dark));
    return c * exp(-0.048 * body * nz * mix(0.65, 0.35, dark));
}

static float4 water(float2 p, uint near, constant Scene &s, constant float4 *frames, Glimpses pictures, texture2d<float> waves, thread float &cover) {
    Hit hit = march(p, near, s);
    cover = hit.cover;
    if (cover <= 0.0) return 0.0;
    float dark = s.view.w;
    float3 q = hit.at, still = facing(q, near, s), n = still;
    if (s.paper.w > 0.0 && (near & 1)) {
        float2 g = (q.xy - s.balls[0].place.xy) / s.balls[0].place.w;
        float own = fall(1.02, 0.90, length(g)) * fall(5.0, 0.0, abs(ballGap(0, q, s)));
        if (own > 0.0) n = normalize(n + float3(waveSlope(waves, g) * s.paper.w * own, 0.0));
    }
    float nz = saturate(-n.z), body = 1.0 - clarity, edge = 2.2 + 0.9 * clarity, rim = pow(1.0 - nz, edge);
    float2 light = normalize(lightWay + s.light.zw * 0.45);
    // 가장자리에서는 휘지 않아, 물 밖의 글자와 끊기지 않고 이어진다.
    float2 bend = n.xy * (1.5 + 0.52 * clamp(-q.z, 0.0, 70.0)) * 0.74 * smoothstep(0.0, 0.45, nz);
    float4 seen = behind(p - bend, s, frames, pictures);
    float3 c = tint(saturate(seen.rgb + s.paper.rgb * (1.0 - seen.a)), n, edge, body, light, s);
    float pit = 0.0;
    if (s.touch.w > 0.0) {   // 손끝에 눌려 파인 자리
        float lit = dot(n.xy, light);
        pit = fall(1.3, 0.35, length(p - s.touch.xy) / s.touch.w) * smoothstep(-6.0, 0.0, s.touch.w - length(q - s.touch.xyz));
        c = mix(c * (1.0 - pit * (0.04 + 0.17 * smoothstep(-0.1, 0.6, -lit))), c + pit * (0.02 + 0.18 * smoothstep(-0.1, 0.6, lit)), dark);
    }
    c = glaze(c, n, -reflect(float3(0.0, 0.0, 1.0), n).y, body, s);
    c = mix(c, mix(c * 0.74, c + 0.34, dark), saturate(1.0 - hit.crease / 1.4) * 0.85);
    // 반짝임은 잔물결에 덜 흔들려 조각나지 않는다.
    float2 r = reflect(float3(0.0, 0.0, 1.0), normalize(mix(n, still, 0.68))).xy + s.light.zw * 0.28 - s.light.xy * 0.55;
    float box = fall(0.21, 0.12, abs(r.x + 0.50)) * fall(0.27, 0.16, abs(r.y + 0.64)), gleam = saturate(gleamAt(r) * (1.0 - pit));
    c = mix(c, mix(c * 0.9, c + 0.06, dark), fall(0.5, 0.0, length(r - float2(-0.5, -0.64))) * 0.6 * body * (1.0 - box));
    c = saturate(mix(c, 1.0, gleam));
    // 비친 것이 없는 자리에서는 바탕 색만큼을 덜어 내고 진짜 화면을 통과시킨다. 바탕 위에서는 빛깔이 같다.
    float3 room = min((c + 1e-5) / (s.paper.rgb + 1e-5), (1.00001 - c) / (1.00001 - s.paper.rgb));
    float ink = smoothstep(0.002, 0.095, max(behind(p, s, frames, pictures).a, seen.a));
    float clear = (1.0 - ink) * min(0.94 * (1.0 - gleam) * (1.0 - 0.5 * rim), min3(room.r, room.g, room.b));
    return float4(max(c - s.paper.rgb * clear, 0.0), 1.0 - clear) * cover;
}

// MARK: 그림자

/// 옆에서 본 겉면이 동그라미보다 얼마나 나왔는지. ballGap 과 같은 식(n.z = 0)이라 그림자가 물의 모양을 그대로 따른다.
static float outline(uint i, float2 c, constant Scene &s) {
    float2 u = c / max(length(c), 1e-3), m = u * u;
    float4 bend = s.balls[i].bend;
    float out = rsqrt(max(1.0 - 1.6 * (bend.x * (m.x - m.y) + bend.y * 2.0 * u.x * u.y - 0.5 * bend.z), 0.2));
    if (i == 0) out += s.heavy.x * u.x * (m.x - 3.0 * m.y) + s.heavy.y * u.y * (3.0 * m.x - m.y) - dot(s.heavy.wz, u);
    return out;
}

/// 바탕에 지는 그림자와 그 속에 모인 빛. 방울마다 제 모양대로 지고, 겹치는 곳은 더 진한 쪽을 따라 매끈하게 이어진다.
/// 더하면 겹친 곳이 검게 맺히고, 섞어 나누면 작은 방울 둘레가 이 빠진다.
static float4 shade(float2 p, uint near, constant Scene &s) {
    float all = 0.0, glow = 0.0, edge = 1e4, dark = s.view.w;
    for (uint left = near; left != 0; left &= left - 1) {
        uint i = ctz(left);
        float4 place = s.balls[i].place;
        float r = place.w, high = max(-place.z, -r * 0.4), up = max(high, 0.0), blur = r + up * 0.5;
        float faint = 1.0 / (1.0 + 0.012 * up), big = smoothstep(4.0, 30.0, r) * faint;   // 떠오를수록 멀고 옅다
        float2 c = p - place.xy, off = float2(0.24, 0.46) * r + float2(0.22, 0.40) * high + s.light.zw * (0.12 * r);
        float2 cast = c - off, contact = c - float2(0.06, 0.18) * r, lit = c - off * 1.5;
        float shadow = fall(0.45, -0.75, (length(cast) - r * outline(i, cast, s)) / blur) * (0.35 * faint + 0.65 * big) * 0.75
                     + fall(0.30, -0.05, (length(contact) - r * outline(i, contact, s) + up * 0.35) / blur) * 0.588 * big;
        float light = fall(0.55, 0.0, length(lit) / (r * outline(i, lit, s))) * big;
        if (i == 0) {   // 큰 물방울은 가운데가 한 겹 더 진하다
            float inner = r * 0.68, most = smoothstep(4.0, 30.0, inner) * faint;
            float2 deep = c - off * 0.68, close = c - float2(0.06, 0.18) * inner, core = c - off * 1.02;
            shadow += fall(1.45, 0.25, length(deep) / (inner * outline(i, deep, s))) * (0.35 * faint + 0.65 * most) * 0.75
                    + fall(1.30, 0.95, length(close) / (inner * outline(i, close, s))) * 0.588 * most;
            light += fall(0.55, 0.0, length(core) / (inner * outline(i, core, s))) * most;
        }
        shadow = min(shadow, 1.0);
        shadow *= shadow;
        shadow *= shadow;
        all += shadow * shadow;
        glow = max(glow, light);
        edge = join(edge, length(c) - r * outline(i, c, s), max(s.balls[i].bend.w, 1.5));
    }
    float shadow = min(sqrt(sqrt(sqrt(all))), 1.0), halo = dark * fall(7.0, 0.0, edge) * 0.13 * (1.0 - 0.45 * clarity);
    glow = min(glow, 1.0);
    float alpha = mix(0.17 * shadow * (1.0 - 0.22 * clarity) - 0.16 * glow * shadow, 0.03 * shadow + 0.14 * glow * (1.0 - 0.3 * clarity) + halo, dark);
    return float4(float3(dark), 1.0) * alpha;
}

// MARK: 말풍선

static inline float plate(float2 p, float2 half_, float r) {
    float2 q = abs(p) - half_ + r;
    return min(max(q.x, q.y), 0.0) + length(max(q, 0.0)) - r;
}

/// 누운 물의 빛깔과 그것이 보이는 정도. 평평한 가운데는 맑아서 보이지 않는다.
static float4 plateLook(float3 n, float roundness, constant Scene &s) {
    float dark = s.view.w, nz = saturate(-n.z);
    float2 tilt = s.light.zw * roundness, light = normalize(lightWay + tilt * 0.45);
    float2 r = reflect(float3(0.0, 0.0, 1.0), n).xy + tilt * 0.28;
    float lit = dot(n.xy, light), bank = pow(1.0 - nz, 1.25), side = smoothstep(-0.4, 1.0, lit), away = smoothstep(0.0, 1.0, -lit);
    float inner = smoothstep(0.06, 0.4, bank) * (1.0 - smoothstep(0.55, 0.98, bank)) * away;
    float box = fall(0.21, 0.12, abs(r.x + 0.50)) * fall(0.27, 0.16, abs(r.y + 0.64)), near = fall(0.5, 0.0, length(r - float2(-0.5, -0.64)));
    float gleam = gleamAt(r) * mix(0.78, 1.0, roundness);
    float3 paper = s.paper.rgb;
    float3 flat_ = mix(paper * (1.0 - bank * (0.115 + 0.26 * side)) + 0.22 * inner + 0.03 * away * bank,
                       paper + bank * (0.145 + 0.30 * side) + 0.10 * bank * away + 0.075 * inner, dark);
    flat_ = mix(flat_, mix(flat_ * 0.9, flat_ + 0.06, dark), near * 0.5 * (1.0 - box));
    float3 round_ = glaze(tint(paper, n, 2.2, 1.0, light, s), n, -r.y, 1.0, s);   // 방울이었을 때는 큰 물방울과 같은 물이다
    round_ = mix(round_, mix(round_ * 0.9, round_ + 0.06, dark), near * 0.6 * (1.0 - box));
    return float4(mix(mix(flat_, round_, roundness), 1.0, gleam), mix(saturate(bank * 1.7 + inner * 1.2 + gleam * 1.2 + near * 0.15), 1.0, roundness));
}

static float4 bubble(float2 p, constant Scene &s) {
    float2 c = p - s.bubble.xy, room = s.bubble.zw;
    float dark = s.view.w, bead = s.bubbleLook.x, age = s.bubbleLook.y, least = min(room.x, room.y);
    // 긴 말풍선은 도중에 모서리가 크게 부풀었다 줄지 않는다.
    float roundness = bead * (1.0 - smoothstep(0.0, 2.8, abs(room.x - room.y) / max(least, 1.0)));
    float r = mix(min(least, mix(min(24.0, least * 0.72), 17.0, bead)), least, roundness * roundness);
    // 갓 앉은 물은 얇은 막으로 퍼지며 가장자리가 두 박자로 일렁인다.
    float flow = smoothstep(0.0, 0.13, age) * (1.0 - smoothstep(0.13, 0.68, age));
    float2 stretch = 1.0, shear = 0.0;
    if (flow > 0.0) {
        float2 u = clamp(c / room, -1.3, 1.3), beat = float2(age * 13.0 + u.y * 2.7, age * 15.08 - u.x * 3.1);
        float2 bulge = min(0.20, 0.35 * least / room) * (1.0 - smoothstep(0.09, 0.39, age)), strength = min(0.052, 2.8 / room);
        stretch += flow * (bulge * u.yx * u.yx + strength * float2(sin(beat.x), cos(beat.y)));
        shear = flow * c / room.yx * (2.0 * bulge * u.yx + strength * float2(2.7 * cos(beat.x), 3.1 * sin(beat.y)));
        c *= stretch;
        r = mix(r, least, flow * 0.66);
    }
    float d = plate(c, room, r);
    float shadow = min(fall(6.5, -4.0, plate(c - float2(1.2, 2.9) * (1.0 + 0.8 * bead), room - float2(1.0, 2.0), r)) * smoothstep(-2.0, 3.0, d) * mix(0.56, 0.8, bead), 1.0);
    float halo = dark * fall(7.0, 0.0, d) * step(0.0, d) * mix(0.045, 0.115, roundness);
    float4 col = float4(float3(dark), 1.0) * mix(0.146 * shadow, 0.024 * shadow + halo, dark);
    float cover = saturate(1.0 - max(d, 0.0) / 1.3), haze = dark * 0.034;
    if (cover <= 0.0) return col;
    if (d < -19.0 && roundness < 0.001) return col + float4(float3(haze), haze) * (1.0 - col.a);
    float2 corner = abs(c) - room + r, u = c / room;
    float2 out = (corner.x > 0.0 && corner.y > 0.0 ? normalize(corner) : corner.x > corner.y ? float2(1.0, 0.0) : float2(0.0, 1.0)) * sign(c);
    if (flow > 0.0 && any(out != 0.0)) out = normalize(out * stretch + out.yx * shear.yx);
    float fill = saturate(1.0 - u.x * u.x) * saturate(1.0 - u.y * u.y), bank = min(8.8, least * 0.68) * (1.0 + 0.45 * fill * fill);
    bank = max(2.0, mix(bank, mix(min(13.0, least), least, roundness), bead));
    float2 slope = mix(out * saturate((d + bank) / bank), u, roundness * roundness * smoothstep(0.0, 0.46, -d / least));
    float4 look = plateLook(float3(slope, -sqrt(saturate(1.0 - dot(slope, slope)))), roundness, s);
    col = mix(col, float4(look.rgb, 1.0), cover * look.a);
    haze *= cover * (1.0 - look.a);
    return col + float4(float3(haze), haze) * (1.0 - col.a);
}

fragment half4 waterFill(Spot in [[stage_in]], constant Scene &s [[buffer(0)]], constant float4 *frames [[buffer(1)]],
                         texture2d<float> waves [[texture(0)]], Glimpses pictures [[texture(1)]]) {
    float cover = 0.0;
    float4 col = in.water ? water(in.at, in.water, s, frames, pictures, waves, cover) : 0.0;
    uint near = in.shadow & ~bubbleBit;
    if (near && cover < 1.0) col += shade(in.at, near, s) * (1.0 - cover);
    if (in.shadow & bubbleBit) col += bubble(in.at, s) * (1.0 - col.a);
    return half4(col);
}
