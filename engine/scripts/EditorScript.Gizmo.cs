using System;

namespace Hezhou
{
    public static partial class EditorScript
    {
        private static float _axisScreenX, _axisScreenY;
        private static int _gizmoAxis; // 0=none, 1=X, 2=Y, 3=Z
        private static int _gizmoMode; // 0=translate, 1=scale, 2=rotate
        private static float _gizmoStartScaleX, _gizmoStartScaleY, _gizmoStartScaleZ;
        private static float _gizmoLastX;
        private static float _gizmoDragStartX;
        private static float _gizmoDragStartY;
        private static float _gizmoStartPosX;
        private static float _gizmoStartPosY;
        private static float _gizmoStartPosZ;

        // 坐标轴由场景通道直接绘制，命中测试使用投影线段，避免透明按钮遮住预览。
        private static void CreateGizmoOverlay() { UpdateGizmoLayout(); }

        private static bool GizmoEnabled()
        {
            return _gameScene != null && _selectedEntityId != 0 && _previewWindowId != 0
                && !_workspace.Collapsed && !_scriptEditorVisible;
        }

        private static void UpdateGizmoLayout()
        {
            // 选中实体的世界矩阵由场景通道读取，避免将上一帧的局部坐标当作世界位置。
            UI.SetGizmo3D(GizmoEnabled(), 0f, 0f, 0f);
        }

        // FFI 的位置字段为局部坐标。只在鼠标命中与聚焦时沿父链应用缩放、旋转和平移。
        private static void GizmoOrigin(out float x, out float y, out float z)
        {
            IntPtr scene = _gameScene.ScenePtr;
            UI.SceneGetEntityPosition(scene, _selectedEntityId, out x, out y, out z);
            for (ulong id = UI.SceneGetParent(scene, _selectedEntityId); id != 0; id = UI.SceneGetParent(scene, id))
            {
                UI.SceneGetEntityScale(scene, id, out float sx, out float sy, out float sz);
                UI.SceneGetEntityRotation(scene, id, out float qx, out float qy, out float qz, out float qw);
                UI.SceneGetEntityPosition(scene, id, out float px, out float py, out float pz);
                x *= sx; y *= sy; z *= sz;
                float tx = 2f * (qy * z - qz * y);
                float ty = 2f * (qz * x - qx * z);
                float tz = 2f * (qx * y - qy * x);
                x += px + qw * tx + qy * tz - qz * ty;
                y += py + qw * ty + qz * tx - qx * tz;
                z += pz + qw * tz + qx * ty - qy * tx;
            }
        }

        private static int HitTestGizmo(float x, float y)
        {
            if (!GizmoEnabled()) return 0;
            float[] viewport = UI.WidgetGetAbsoluteLayout(_previewWindowId);
            if (viewport == null || viewport.Length < 4 || viewport[2] <= 0f || viewport[3] <= 0f
                || x < viewport[0] || y < viewport[1]
                || x >= viewport[0] + viewport[2] || y >= viewport[1] + viewport[3]) return 0;
            GizmoOrigin(out float ex, out float ey, out float ez);
            UI.PreviewCamera camera = UI.CurrentCamera;
            if (!camera.Project(viewport, ex, ey, ez, out float cx, out float cy)) return 0;
            int nearest = 0;
            float tolerance = 8f * _contentScale;
            float best = tolerance * tolerance;
            const float axisLength = 2f; // 与 gizmo_vertex_data 一致
            for (int axis = 1; axis <= 3; axis++)
            {
                float endX = ex + (axis == 1 ? axisLength : 0f);
                float endY = ey + (axis == 2 ? axisLength : 0f);
                float endZ = ez + (axis == 3 ? axisLength : 0f);
                if (!camera.Project(viewport, endX, endY, endZ, out float sx, out float sy)) continue;
                float dx = sx - cx, dy = sy - cy;
                float length2 = dx * dx + dy * dy;
                if (length2 < 1f) continue;
                float t = Math.Max(0f, Math.Min(1f, ((x - cx) * dx + (y - cy) * dy) / length2));
                float rx = x - cx - t * dx, ry = y - cy - t * dy;
                float distance2 = rx * rx + ry * ry;
                if (distance2 >= best) continue;
                best = distance2;
                nearest = axis;
                _axisScreenX = axisLength * dx / length2;
                _axisScreenY = axisLength * dy / length2;
            }
            return nearest;
        }

        private static void BeginGizmoDrag(int axis, float x, float y)
        {
            if (_gameScene == null || _selectedEntityId == 0) return;
            _gizmoAxis = axis;
            _gizmoDragStartX = x;
            _gizmoDragStartY = y;
            UI.SceneGetEntityPosition(_gameScene.ScenePtr, _selectedEntityId,
                out _gizmoStartPosX, out _gizmoStartPosY, out _gizmoStartPosZ);
            UI.SceneGetEntityScale(_gameScene.ScenePtr, _selectedEntityId,
                out _gizmoStartScaleX, out _gizmoStartScaleY, out _gizmoStartScaleZ);
            _gizmoLastX = x;
            CaptureUndoSnapshot();
        }

        private static void UpdateGizmoDrag(float x, float y)
        {
            if (_gizmoAxis == 0 || _gameScene == null || _selectedEntityId == 0) return;
            float distance = (x - _gizmoDragStartX) * _axisScreenX + (y - _gizmoDragStartY) * _axisScreenY;
            float px = _gizmoStartPosX + (_gizmoAxis == 1 ? distance : 0f);
            float py = _gizmoStartPosY + (_gizmoAxis == 2 ? distance : 0f);
            float pz = _gizmoStartPosZ + (_gizmoAxis == 3 ? distance : 0f);
            if (_gizmoMode == 1)
            {
                float factor = Math.Max(0.05f, 1f + distance);
                float sx = _gizmoAxis == 1 ? _gizmoStartScaleX * factor : _gizmoStartScaleX;
                float sy = _gizmoAxis == 2 ? _gizmoStartScaleY * factor : _gizmoStartScaleY;
                float sz = _gizmoAxis == 3 ? _gizmoStartScaleZ * factor : _gizmoStartScaleZ;
                UI.SceneSetEntityScale(_gameScene.ScenePtr, _selectedEntityId, sx, sy, sz);
                if (_statusItem != null) _statusItem.Text = "Gizmo 缩放: " + factor.ToString("F2");
            }
            else if (_gizmoMode == 2)
            {
                float deltaX = x - _gizmoLastX;
                _gizmoLastX = x;
                UI.SceneRotateEntity(_gameScene.ScenePtr, _selectedEntityId, deltaX * 0.5f);
                if (_statusItem != null) _statusItem.Text = "Gizmo 旋转";
            }
            else
            {
                UI.SceneSetEntityPosition(_gameScene.ScenePtr, _selectedEntityId, px, py, pz);
                if (_statusItem != null) _statusItem.Text = "Gizmo: X=" + px.ToString("F2") + " Y=" + py.ToString("F2") + " Z=" + pz.ToString("F2");
            }
            _propertiesDirty = true;
        }

        private static void EndGizmoDrag()
        {
            _gizmoAxis = 0;
        }

        public static void TestGizmoCycleMode()
        {
            _gizmoMode = (_gizmoMode + 1) % 3;
            if (_statusItem != null)
            {
                string[] names = new string[] { "平移", "缩放", "旋转" };
                _statusItem.Text = "Gizmo 模式: " + names[_gizmoMode];
            }
        }

        public static int TestGetGizmoMode() { return _gizmoMode; }

        public static void TestFocusGizmoEntity()
        {
            if (_gameScene == null || _selectedEntityId == 0) return;
            GizmoOrigin(out float x, out float y, out float z);
            _orbitTargetX = x; _orbitTargetY = y; _orbitTargetZ = z;
            _orbitYaw = _orbitPitch = 0f;
            _orbitDistance = 3f;
            _cameraX = x; _cameraY = y; _cameraZ = z + 3f;
            _cameraYaw = 0f; _cameraPitch = 0f;
            UI.SetCameraParams(_cameraYaw, _cameraPitch, _cameraX, _cameraY, _cameraZ);
        }

        public static void TestGizmoNudge(float dx, float dy)
        {
            if (_gameScene == null || _selectedEntityId == 0) return;
            UI.SceneGetEntityPosition(_gameScene.ScenePtr, _selectedEntityId,
                out float x, out float y, out float z);
            UI.SceneSetEntityPosition(_gameScene.ScenePtr, _selectedEntityId, x + dx, y + dy, z);
            _propertiesDirty = true;
        }

        public static float[] TestGetScale(ulong entityId)
        {
            float x = 1, y = 1, z = 1;
            if (_gameScene != null && entityId != 0)
                UI.SceneGetEntityScale(_gameScene.ScenePtr, entityId, out x, out y, out z);
            return new float[] { x, y, z };
        }

        public static void TestGizmoScale(float factor)
        {
            if (_gameScene == null || _selectedEntityId == 0) return;
            UI.SceneGetEntityScale(_gameScene.ScenePtr, _selectedEntityId,
                out float sx, out float sy, out float sz);
            UI.SceneSetEntityScale(_gameScene.ScenePtr, _selectedEntityId, sx * factor, sy * factor, sz * factor);
            _propertiesDirty = true;
        }

        public static bool TestGizmoVisible()
        {
            if (!GizmoEnabled()) return false;
            float[] viewport = UI.WidgetGetAbsoluteLayout(_previewWindowId);
            return viewport != null && viewport.Length >= 4 && viewport[2] > 0f && viewport[3] > 0f;
        }
    }
}
