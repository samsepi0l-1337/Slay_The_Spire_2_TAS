using System.Collections;
using System.Reflection;
using Godot;
using MegaCrit.Sts2.Core.Combat;
using MegaCrit.Sts2.Core.Map;
using MegaCrit.Sts2.Core.Nodes.Rooms;
using MegaCrit.Sts2.Core.Nodes.Screens.Map;
using MegaCrit.Sts2.Core.Runs;

namespace Sts2TasMod;

public static class RunFlow
{
    public static Dictionary<string, object?> OutOfCombat()
    {
        try
        {
            var run = RunManager.Instance?.DebugOnlyGetState();
            var act = (run?.CurrentActIndex ?? 0) + 1;
            var floor = run?.ActFloor ?? 0;
            var architect = IsArchitect(run);
            if (IsLoading() || TravelSettling())
            {
                return Frame("menu", act, floor, architect, "loading", [], loading: true);
            }
            if (OverlayClicks.HasRewardUi())
            {
                return SelectionFrame("card_reward", act, floor, architect);
            }
            var map = MapChoices();
            if (map.Count > 0 || (MapIsOpen() && !MapStranded()))
            {
                var actions = map.Select((_, i) => Decisions.Act("choose_map_node", ("node_slot", i))).ToList();
                return Frame("map", act, floor, architect, "map", actions, "map_choices", map);
            }
            if (RoomChoices.Capture() is RoomChoices.World world)
            {
                var key = world.Phase switch { "rest" => "rest_choices", "shop" => "shop_choices", _ => "reward_choices" };
                return Frame(world.Phase, act, floor, architect, "world", world.Actions, key, world.Choices);
            }
            var eventActions = EventReward.EventActions();
            if (eventActions.Count > 0)
            {
                return Frame("event", act, floor, architect, "event", eventActions, "event_choices", eventActions);
            }
            List<Dictionary<string, object?>> menu = architect ? [] : [Decisions.Act("choose_event_option", ("choice_slot", 0))];
            return Frame(architect ? "terminal" : "event", act, floor, architect, DetectUi(), menu, "event_choices", menu);
        }
        catch (Exception ex)
        {
            GD.PrintErr($"Sts2TasMod OutOfCombat failed: {ex}");
            return Frame("menu", 1, 0, false, "loading", [], loading: true);
        }
    }

    public static void Apply(string actionType, int? slot)
    {
        GD.Print($"Sts2TasMod apply {actionType} slot={slot} ui={DetectUi()}");
        if (TravelSettling())
        {
            GD.Print($"Sts2TasMod {actionType} ignored: travel settling");
            return;
        }
        if (MenuNav.OnMenuScreens())
        {
            MenuNav.ClickMenu();
            return;
        }
        if (OverlayClicks.HasRewardUi() && DetectUi() != "map")
        {
            OverlayClicks.ClaimRewards(slot);
            return;
        }
        if (MapStranded())
        {
            NMapScreen.Instance!.Close();
            GD.Print("Sts2TasMod map closed: travel disabled over a room with choices");
        }
        if (MapIsOpen())
        {
            try
            {
                ChooseMap(slot ?? 0);
            }
            catch (Exception ex)
            {
                GD.Print($"Sts2TasMod map not ready: {ex.Message}");
            }
            return;
        }
        if (ScreenAdvance.TryWorld(actionType, slot))
        {
            return;
        }
        if (InEventRoom())
        {
            EventReward.ChooseEvent(slot ?? 0);
            return;
        }
        if (actionType == "choose_map_node")
        {
            ChooseMap(slot ?? 0);
            return;
        }
        if (actionType == "choose_reward")
        {
            OverlayClicks.ClaimRewards(slot);
            return;
        }
        MenuNav.ClickMenu();
    }

    internal static bool InEventRoom()
    {
        try
        {
            if (MapIsOpen())
            {
                return false;
            }
            var room = NEventRoom.Instance;
            if (room is null || !room.IsInsideTree())
            {
                return false;
            }
            return room is not CanvasItem canvas || canvas.IsVisibleInTree();
        }
        catch (Exception)
        {
            return false;
        }
    }

    internal static bool MapIsOpen()
    {
        try
        {
            return NMapScreen.Instance is { IsOpen: true };
        }
        catch (Exception)
        {
            return false;
        }
    }

    internal static bool IsVictory()
    {
        var root = Nodes.Root();
        foreach (var name in new[] { "NVictoryScreen", "NVictoryOverlay", "NRunCompleteScreen", "NGameWinOverlay", "NCreditsScreen" })
        {
            if (Nodes.FindType(root, name) is Node node && Nodes.IsShown(node))
            {
                return true;
            }
        }
        return false;
    }

    internal static bool IsArchitect(object? run)
    {
        if (run is null)
        {
            return false;
        }
        foreach (var name in new[] { "CurrentMapPoint", "MapLocation", "CurrentRoom" })
        {
            var value = run.GetType().GetProperty(name)?.GetValue(run)?.ToString() ?? "";
            if (value.Contains("Architect", StringComparison.OrdinalIgnoreCase))
            {
                return true;
            }
        }
        return Engine.GetMainLoop() is SceneTree tree && Nodes.FindType(tree.Root, "NArchitectVfx") is not null;
    }

    internal static string DetectUi()
    {
        if (MenuNav.GameOverVisible()) { return "game_over"; }
        if (MenuNav.OnMenuScreens()) { return "menu"; }
        if (MapIsOpen()) { return "map"; }
        if (InEventRoom()) { return "event"; }
        var root = Nodes.Root();
        if (Nodes.FindType(root, "NRewardsScreen") is Node rewards && Nodes.IsShown(rewards)) { return "rewards"; }
        if (Nodes.FindType(root, "NCardRewardSelectionScreen") is Node cards && Nodes.IsShown(cards)) { return "rewards"; }
        if (ScreenAdvance.InWorldRoom()) { return "world"; }
        if (IsLoading()) { return "loading"; }
        return "unknown";
    }

    /// Card/reward selection overlay; in combat (Headbutt, discovery, ...) the phase stays "combat".
    internal static Dictionary<string, object?> SelectionFrame(string phase, int act, int floor, bool architect)
    {
        var choices = SelectChoices.Capture(OverlayClicks.AwaitingConfirm);
        var actions = choices.Select((_, i) => Decisions.Act("choose_reward", ("choice_slot", i))).ToList();
        return Frame(phase, act, floor, architect, "rewards", actions, "reward_choices", choices);
    }

    private static Dictionary<string, object?> Frame(
        string phase,
        int act,
        int floor,
        bool architect,
        string ui,
        List<Dictionary<string, object?>> actions,
        string choiceKey = "event_choices",
        object? choices = null,
        bool loading = false
    )
    {
        var player = PlayerState.LocalPlayer();
        if (loading)
        {
            actions = [];
            phase = "menu";
        }
        else if (phase != "terminal")
        {
            actions.AddRange(PotionActions.Discards(player));
        }
        var frame = SnapshotFactory.Base(architect ? "terminal" : phase, act, floor, architect ? "architect" : loading ? "loading" : phase, player);
        frame[choiceKey] = choices ?? Array.Empty<object>();
        frame["valid_actions"] = actions;
        var extras = (Dictionary<string, object?>)frame["extras"]!;
        extras["architect"] = architect;
        extras["act3_boss_cleared"] = architect || IsVictory();
        extras["victory"] = IsVictory();
        extras["loading"] = loading;
        extras["ui"] = loading ? "loading" : ui;
        return frame;
    }

    private static List<Dictionary<string, object?>> MapChoices()
    {
        if (TravelLocked())
        {
            return [];
        }
        return TravelablePoints().Select(point => new Dictionary<string, object?>
        {
            ["kind"] = point.PointType.ToString().ToLowerInvariant(),
            ["id"] = point.PointType.ToString().ToUpperInvariant(),
            ["row"] = point.coord.row,
            ["col"] = point.coord.col
        }).ToList();
    }

    private static void ChooseMap(int slot)
    {
        var points = TravelablePoints();
        if (NMapScreen.Instance is null || points.Count == 0 || slot < 0 || slot >= points.Count)
        {
            throw new InvalidOperationException("no travelable map node");
        }
        if (TravelLocked())
        {
            GD.Print($"Sts2TasMod map slot={slot} ignored: travel in progress");
            return;
        }
        _lastTravelMs = System.Environment.TickCount64;
        _ = NMapScreen.Instance.TravelToMapCoord(points[slot].coord);
        GD.Print($"Sts2TasMod map slot={slot}");
    }

    private static long _lastTravelMs = long.MinValue / 2;

    /// A second TravelToMapCoord while the first room loads builds two combats and kills the turn loop
    /// ("X must be added to a CombatState"), so travel only when the map allows it and not right after a click.
    private static bool TravelSettling() =>
        StrandedMap.TravelSettling(NMapScreen.Instance?.IsTraveling ?? false, System.Environment.TickCount64 - _lastTravelMs);

    private static bool MapStranded()
    {
        var screen = NMapScreen.Instance;
        return screen is not null && StrandedMap.Is(MapIsOpen(), screen.IsTraveling, screen.IsTravelEnabled,
            System.Environment.TickCount64 - _lastTravelMs, RoomChoices.Capture() is not null);
    }

    private static bool TravelLocked()
    {
        var enabled = NMapScreen.Instance?.GetType().GetProperty("IsTravelEnabled")?.GetValue(NMapScreen.Instance) as bool?;
        return enabled == false || System.Environment.TickCount64 - _lastTravelMs < StrandedMap.TravelGuardMs;
    }

    private static List<MapPoint> TravelablePoints()
    {
        var result = new List<MapPoint>();
        NMapScreen? map;
        try
        {
            map = NMapScreen.Instance is { IsOpen: true } open ? open : null;
        }
        catch (Exception)
        {
            return result;
        }
        if (map is null)
        {
            return result;
        }
        var field = map.GetType().GetField("_mapPointDictionary", BindingFlags.Instance | BindingFlags.NonPublic);
        if (field?.GetValue(map) is not IDictionary dict)
        {
            return result;
        }
        foreach (DictionaryEntry entry in dict)
        {
            var state = entry.Value?.GetType().GetProperty("State")?.GetValue(entry.Value)?.ToString();
            if (state == "Travelable" && entry.Value is NMapPoint node)
            {
                result.Add(node.Point);
            }
        }
        return result;
    }

    private static bool IsLoading()
    {
        var root = Nodes.Root();
        if (CombatManager.Instance is { IsInProgress: true }) { return false; }
        try
        {
            if (NMapScreen.Instance is { IsOpen: true }) { return false; }
        }
        catch (Exception) { }
        if (MenuNav.OnMenuScreens()) { return false; }
        if (Nodes.FindType(root, "NRewardsScreen") is Node rewards && Nodes.IsShown(rewards)) { return false; }
        if (Nodes.FindType(root, "NCardRewardSelectionScreen") is Node cards && Nodes.IsShown(cards)) { return false; }
        if (IsVictory()) { return false; }
        if (InEventRoom()) { return false; }
        if (ScreenAdvance.InWorldRoom()) { return false; }
        return true;
    }
}
