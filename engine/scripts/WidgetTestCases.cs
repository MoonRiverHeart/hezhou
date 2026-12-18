using System;

namespace Hezhou
{
    // 直接走 C# → 原生控件的契约测试，宿主一次性创建，退出时回收整棵子树。
    internal static class WidgetTestCases
    {
        public static void Register(UITestPlan plan)
        {
            plan.Add("intent.tree_view", () => InPanel(TreeView));
            plan.Add("intent.dock_transfer", () => InPanel(DockTransfer));
            plan.Add("intent.inspector_row", () => InPanel(InspectorRow));
        }

        private static string InPanel(Func<ulong, string> test)
        {
            uint before = UI.WidgetGetTotalCount();
            ulong host = UI.CreatePanel(UI.GetRootId(), 0, 0, 640, 320);
            TestCheck.Require(host != 0, "创建测试面板失败");
            string detail;
            try
            {
                detail = test(host);
            }
            finally
            {
                UI.RemoveWidget(host);
            }
            TestCheck.Equal(before, UI.WidgetGetTotalCount(), "测试面板存在残留控件");
            return detail;
        }

        private static string TreeView(ulong host)
        {
            const ulong entity = 0x100000001UL;
            ulong tree = UI.CreateTreeView(host, 0, 0, 320, 240);
            ulong parent = UI.TreeViewAddNode(tree, 0, "场景", 0, true);
            ulong child = UI.TreeViewAddNode(tree, parent, "模型", entity, false);
            TestCheck.Require(tree != 0 && parent != 0 && child != 0, "创建树节点失败");
            UI.TreeNodeSetIcon(parent, IconId.Folder);
            UI.TreeNodeSetIcon(child, IconId.Cube);
            UI.TreeViewExpandNode(tree, parent);
            TestCheck.Require(UI.TreeViewIsNodeExpanded(tree, parent), "展开父节点失败");
            UI.TreeViewSetSelected(tree, child);
            TestCheck.Equal(child, UI.TreeViewGetSelected(tree), "选中子节点");
            TestCheck.Equal(entity, UI.TreeNodeGetUserData(child), "实体 ID 被截断");
            ulong[] range = UI.TreeViewRange(tree, parent, child);
            TestCheck.Equal(2, range.Length, "可见选区长度");
            TestCheck.Equal(0UL, range[0], "选区起点");
            TestCheck.Equal(entity, range[1], "选区终点");
            UI.TreeViewClearSelection(tree);
            TestCheck.Equal(0UL, UI.TreeViewGetSelected(tree), "清空选区");
            UI.TreeViewCollapseNode(tree, parent);
            TestCheck.Require(!UI.TreeViewIsNodeExpanded(tree, parent), "折叠父节点失败");
            TestCheck.Equal(0, UI.TreeViewRange(tree, parent, child).Length, "折叠后包含隐藏节点");
            UI.TreeViewExpandNode(tree, parent);
            UI.TreeViewSetSelected(tree, child);
            UI.TreeViewRemoveNode(tree, parent);
            TestCheck.Equal(0UL, UI.TreeViewGetSelected(tree), "删除分支后仍有选中节点");
            TestCheck.Equal(0u, UI.WidgetGetChildCount(tree), "删除分支后遗留子节点");
            return "树节点展开、折叠、选择、清空、删除分支";
        }

        private static string DockTransfer(ulong host)
        {
            ulong source = UI.CreateTabWidget(host, 0, 0, 300, 240);
            ulong target = UI.CreateTabWidget(host, 320, 0, 300, 240);
            ulong page = UI.CreateVStack(source, 4);
            ulong field = UI.CreateInputField(page, 120, 24);
            UI.InputFieldSetText(field, "draft");
            UI.TabWidgetAddTab(source, "编辑", page);
            TestCheck.Require(!UI.DockTransfer(source, source, page, 0), "不能原地转移");
            TestCheck.Require(UI.DockTransfer(source, target, page, 0), "转移标签失败");
            TestCheck.Equal(0UL, UI.TabWidgetGetTabCount(source), "源区域标签数");
            TestCheck.Equal(1UL, UI.TabWidgetGetTabCount(target), "目标区域标签数");
            TestCheck.Equal(target, UI.WidgetGetParent(page), "标签页归属");
            TestCheck.Equal(page, UI.WidgetGetChildId(target, 0), "页面 ID 变化");
            TestCheck.Require(!UI.DockTransfer(source, target, page, 0), "错误来源被接受");
            TestCheck.Require(UI.DockTransfer(target, source, page, 0), "还原标签失败");
            TestCheck.Equal(source, UI.WidgetGetParent(page), "归还后标签页归属");
            TestCheck.Equal(field, UI.WidgetGetChildId(page, 0), "输入框 ID 变化");
            TestCheck.Equal("draft", UI.InputFieldGetText(field), "标签往返丢失输入");
            UI.TabWidgetAddTab(source, "浏览", UI.CreateVStack(source, 4));
            UI.TabWidgetSetReorderable(source, true);
            UI.TabWidgetMoveTab(source, 0, 1);
            UI.TabWidgetSetActive(source, 0);
            TestCheck.Require(UI.TabWidgetSelectContent(source, page), "重排后按内容激活失败");
            TestCheck.Equal(1UL, UI.TabWidgetGetActive(source), "重排后激活了错误的页面");
            TestCheck.Require(!UI.TabWidgetSelectContent(target, page), "错误区域接受了内容 ID");
            return "跨区往返保留输入，重排后按内容 ID 激活正确页面";
        }

        private static ulong CheckChild(ulong row, uint index, string type)
        {
            ulong id = UI.WidgetGetChildId(row, index);
            TestCheck.Equal(type, UI.WidgetGetType(id), "属性行第 " + index + " 个子控件");
            return id;
        }

        private static string InspectorRow(ulong host)
        {
            const uint vector3 = 1, boolean = 3;
            ulong position = UI.InspectorRow(host, "位置", vector3, false);
            ulong readOnly = UI.InspectorRow(host, "只读向量", vector3, true);
            ulong visible = UI.InspectorRow(host, "显示", boolean, false);
            TestCheck.Equal(4u, UI.WidgetGetChildCount(position), "向量名称和三个分量");
            TestCheck.Equal(4u, UI.WidgetGetChildCount(readOnly), "只读向量分量数");
            CheckChild(position, 0, "Label");
            for (uint axis = 1; axis <= 3; ++axis)
            {
                CheckChild(readOnly, axis, "Label");
                ulong input = CheckChild(position, axis, "InputField");
                UI.InputFieldSetText(input, axis.ToString());
                TestCheck.Equal(axis.ToString(), UI.InputFieldGetText(input), "向量回读");
            }
            ulong checkbox = CheckChild(visible, 1, "Checkbox");
            UI.CheckboxSetChecked(checkbox, true);
            TestCheck.Require(UI.CheckboxGetChecked(checkbox), "布尔属性写入失败");
            TestCheck.Equal(0UL, UI.InspectorRow(host, "无效", uint.MaxValue, false), "无效类型被接受");
            TestCheck.Equal(3u, UI.WidgetGetChildCount(host), "无效属性行留下了子节点");
            return "可编辑向量、只读向量、布尔开关与无效类型";
        }
    }
}
