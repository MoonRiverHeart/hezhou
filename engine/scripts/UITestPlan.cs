using System;
using System.Collections.Generic;

namespace Hezhou
{
    // 保持 hezhou.autotest.v1 的字段。遍历、意图和视觉用例都在操作结束后提交一次结果。
    public class TestStep
    {
        public int StepNumber;
        public ulong WidgetId;
        public string WidgetType;
        public float ClickX;
        public float ClickY;
        public string ScreenshotPath = "";
        public bool Success;
        public string ErrorMessage = "";
        public float[] Layout;
        public string WidgetPath;

        internal void Capture(string path, Action verifyFrame)
        {
            try
            {
                int result = UI.CaptureScreenshotToFile(path);
                TestCheck.Require(result == 0, "screenshot failed: code " + result);
                ScreenshotPath = path;
                // 待渲染器真正完成切换后检查，失败时仍保留该帧供排查。
                if (verifyFrame != null) verifyFrame();
            }
            catch (Exception ex)
            {
                Success = false;
                ErrorMessage = ex.Message;
            }
        }
    }

    internal sealed class TestResults
    {
        private readonly List<TestStep> _items = new List<TestStep>();
        public int Count { get { return _items.Count; } }
        public int Passed { get; private set; }
        public int Failed { get { return Count - Passed; } }
        public TestStep this[int index] { get { return _items[index]; } }

        public void Add(TestStep result)
        {
            result.StepNumber = Count + 1;
            _items.Add(result);
            if (result.Success) Passed++;
        }
    }

    // 只注册动作，不在注册阶段操作编辑器。视觉用例在动作成功后等待指定帧数再截图。
    internal sealed class UITestPlan
    {
        internal sealed class Scenario
        {
            private readonly string _name;
            private readonly Func<string> _run;
            public readonly int? CaptureAfterFrames;
            public readonly Action VerifyFrame;

            public Scenario(string name, Func<string> run, int? captureAfterFrames, Action verifyFrame)
            {
                _name = name;
                _run = run;
                CaptureAfterFrames = captureAfterFrames;
                VerifyFrame = verifyFrame;
            }

            public TestStep Execute()
            {
                var step = new TestStep {
                    WidgetType = CaptureAfterFrames.HasValue ? "Visual" : "Intent",
                    WidgetPath = _name
                };
                try
                {
                    step.ErrorMessage = _run() ?? "";
                    step.Success = true;
                }
                catch (Exception ex)
                {
                    step.ErrorMessage = ex.Message;
                }
                return step;
            }
        }

        private readonly HashSet<string> _names = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        private readonly List<Scenario> _cases = new List<Scenario>();
        public int Count { get { return _cases.Count; } }
        public Scenario this[int index] { get { return _cases[index]; } }

        public void Add(string name, Func<string> run)
        {
            Register(name, run, null, null);
        }

        public void Capture(string name, Action setup, int waitFrames = 3, Action verifyFrame = null)
        {
            if (waitFrames < 0) throw new ArgumentOutOfRangeException("waitFrames");
            Register(name, () => { setup(); return ""; }, waitFrames, verifyFrame);
        }

        private void Register(string name, Func<string> run, int? waitFrames, Action verifyFrame)
        {
            if (string.IsNullOrWhiteSpace(name) || !_names.Add(name))
                throw new ArgumentException("测试用例名为空或重复: " + name);
            _cases.Add(new Scenario(name, run, waitFrames, verifyFrame));
        }
    }

    internal static class TestCheck
    {
        public static void Require(bool condition, string message)
        {
            if (!condition) throw new InvalidOperationException(message);
        }

        public static void Equal<T>(T expected, T actual, string message)
        {
            if (!EqualityComparer<T>.Default.Equals(expected, actual))
                throw new InvalidOperationException(message + " expected=" + expected + ", actual=" + actual);
        }

        public static void Near(float expected, float actual, string message, float tolerance = 0.001f)
        {
            Require(Math.Abs(expected - actual) <= tolerance,
                message + " expected=" + expected + ", actual=" + actual);
        }
    }
}
