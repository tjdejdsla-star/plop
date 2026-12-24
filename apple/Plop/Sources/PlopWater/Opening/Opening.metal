// 앱을 켤 때의 방울들. 자리는 Plunge 가 정하고 여기서는 한 덩어리의 물로 잇는다. y 는 위로 커진다.
#include <metal_stdlib>
using namespace metal;

static float2 pair(device const float *v, int i) { return float2(v[i], v[i + 1]); }

static float melted(float a, float b, float width) {
    float h = max(width - abs(a - b), 0.0) / width;
    return min(a, b) - h * h * width * 0.25;
}

/// v: 자리 x y, 반지름, 길어진 만큼, 그 방향 x y.
static float drop(float2 p, device const float *v) {
    float2 off = p - pair(v, 0), way = pair(v, 4);
    float2 q = float2(dot(off, way), dot(off, float2(-way.y, way.x)));
    float s = 1.0 + v[3];
    return (length(float2(q.x / s, q.y * s)) - v[2]) * min(s, 1.0 / s);
}

/// v: 밑, 휘는 자리, 끝, 밑과 끝의 굵기.
static float stream(float2 p, device const float *v) {
    float2 a = pair(v, 0), b = pair(v, 2), c = pair(v, 4), line = c - a;
    float t = saturate(dot(p - a, line) / max(dot(line, line), 1e-6));
    float2 lift = a - 2.0 * b + c;
    for (int k = 0; k < 4; k++) {
        float2 off = a + 2.0 * t * (b - a) + t * t * lift - p, way = 2.0 * (b - a + t * lift);
        t = saturate(t - dot(off, way) / max(dot(way, way) + 2.0 * dot(off, lift), 1e-4));
    }
    float2 at = a + 2.0 * t * (b - a) + t * t * lift;
    return length(p - at) - (v[7] + (v[6] - v[7]) * pow(1.0 - t, 2.4));
}

/// 두 방울에 함께 닿는 오목한 원 둘 사이. bend 는 그 원의 반지름.
static float waist(float2 p, device const float *a, device const float *b, float bend) {
    float2 off = pair(b, 0) - pair(a, 0);
    float far = max(length(off), 1e-4);
    float2 way = off / far, q = p - pair(a, 0);
    float x = dot(q, way), y = abs(way.x * q.y - way.y * q.x);
    float near = a[2] + bend, other = b[2] + bend, along = (far * far + near * near - other * other) / (2.0 * far);
    float out = sqrt(max(near * near - along * along, 0.0));
    return max(max((y * along - x * out) / near, (y * (far - along) - (far - x) * out) / other), bend - length(float2(x - along, y - out)));
}

/// r: 가운데 x y, 한 단위의 포인트, 한 픽셀의 포인트, 바닥의 물 반너비와 반높이, 바닥이 있으면 1, 큰 방울·물줄기·모두가 섞이는 폭,
///    이어진 만큼, 두 목의 굽이, 속이 맑아진 만큼, 남은 테의 폭, 진하기, 그다음 여섯은 큰 방울.
[[ stitchable ]] half4 opening(float2 place, half4 ink, device const float *r, int, device const float *beads, int beadSize, device const float *jets, int jetSize) {
    float2 p = float2(place.x - r[0], r[1] - place.y) / r[2];
    int count = beadSize / 6;
    float water = 1e4;
    for (int i = 0; i < count; i++) water = min(water, drop(p, beads + i * 6));
    if (r[10] > 0.0 && count >= 6) {
        for (int k = 0; k < 2; k++) {
            device const float *a = beads + k * 18, *b = a + 6;
            float one = drop(p, a), two = drop(p, b);
            float soft = melted(one, two, max(0.37 * r[10], 1e-3)), firm = min(min(one, two), waist(p, a, b, r[11 + k]));
            water = min(water, mix(soft, firm, smoothstep(0.7, 1.0, r[10])));
        }
    }

    float big = r[18] > 0.0 ? drop(p, r + 16) : 1e4, pool = 1e4;
    if (r[5] > 0.0) {
        float2 half_ = pair(r, 4);
        float k = length(p / half_);
        pool = max(k * (k - 1.0) / max(length(p / (half_ * half_)), 1e-6), max(abs(p.x) - half_.x, abs(p.y) - half_.y));
    }
    float wet = melted(pool, big, r[7]);
    float up = 1e4;
    for (int i = 0; i < jetSize / 8; i++) up = min(up, stream(p, jets + i * 8));
    wet = melted(wet, up, r[8]);
    if (r[6] > 0.0) wet = max(wet, min(pool, -p.y));
    water = melted(water, wet, r[9]);

    float seen = saturate(0.5 - water * r[2] / r[3]);
    seen *= mix(1.0, smoothstep(-r[14], 0.0, r[18] > 0.0 ? big : water), r[13]) * r[15];
    return ink * half(seen);
}
