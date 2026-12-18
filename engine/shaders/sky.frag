#version 450

layout(location = 0) in vec2 fragUV;
layout(location = 0) out vec4 outColor;

layout(push_constant) uniform Sky {
    vec4 top;
    vec4 bottom;
} sky;

void main() {
    // 预览为 RGBA，Vulkan 的正高度视口在顶部取 v=0。
    outColor = mix(sky.top, sky.bottom, clamp(fragUV.y, 0.0, 1.0));
}
