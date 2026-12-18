#version 450
layout(location = 0) in vec2 fragUV;
layout(location = 0) out vec4 outColor;

layout(push_constant) uniform Sky {
    vec4 top;
    vec4 bottom;
    vec4 eye_yaw;
    vec4 lens;
} sky;

// 在屏幕空间滤波，网格投影窄于两像素时淡出，避免地平线附近的摩尔纹。
float gridLine(vec2 p) {
    vec2 width = max(fwidth(p), vec2(1e-6));
    vec2 dist = abs(fract(p + 0.5) - 0.5) / width;
    vec2 line = (1.0 - smoothstep(vec2(0.1), vec2(0.94), dist))
        * (1.0 - smoothstep(vec2(0.25), vec2(0.5), width));
    return max(line.x, line.y);
}

void main() {
    gl_FragDepth = 1.0;
    if (sky.lens.w < 0.5) {
        outColor = mix(sky.top, sky.bottom, fragUV.y);
        return;
    }

    float yaw = sky.eye_yaw.w, pitch = sky.lens.x;
    vec3 flatForward = vec3(sin(yaw), 0, -cos(yaw));
    vec3 right = vec3(cos(yaw), 0, sin(yaw));
    vec3 up = flatForward * sin(pitch) + vec3(0, cos(pitch), 0);
    vec3 forward = flatForward * cos(pitch) - vec3(0, sin(pitch), 0);
    vec2 uv = (fragUV * 2.0 - 1.0) * sky.lens.y * vec2(sky.lens.z, -1.0);
    vec3 ray = forward + right * uv.x + up * uv.y;
    if (sky.lens.w < 1.5) {
        float elevation = normalize(ray).y;
        outColor = vec4(mix(sky.bottom.rgb, sky.top.rgb, smoothstep(-0.48, 0.48, elevation)), 1.0);
        return;
    }

    // 未归一化的射线在相机前向的分量恒为 1。求交参数就是视空间深度。
    float t = -sky.eye_yaw.y / (abs(ray.y) < 1e-6 ? 1e-6 : ray.y);
    vec2 point = sky.eye_yaw.xz + t * ray.xz;
    float minor = gridLine(point);
    float major = gridLine(point * 0.1);
    vec2 axes = 1.0 - smoothstep(vec2(0.35), vec2(1.35), abs(point) / max(fwidth(point), vec2(1e-6)));
    float near = sky.top.w, far = sky.bottom.w;
    if (t < near || t >= far || abs(ray.y) < 1e-6) discard;
    // 提前少量深度，使放在 y=0 的地面同样显示网格，前景物体仍能遮挡。
    gl_FragDepth = max(0.0, far / (far - near) * (1.0 - near / t) - 0.000002);
    float fade = 1.0 - smoothstep(min(4.0, far * 0.2), min(50.0, far), length(t * ray));
    vec3 color = mix(vec3(0.44, 0.56, 0.68), vec3(0.92, 0.16, 0.12), axes.y);
    color = mix(color, vec3(0.08, 0.3, 0.9), axes.x);
    float alpha = max(max(0.10 * minor, 0.24 * major), 0.65 * max(axes.x, axes.y));
    outColor = vec4(color, alpha * fade);
}
