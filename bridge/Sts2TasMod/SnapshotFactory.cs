using Godot;
using MegaCrit.Sts2.Core.Combat;
using MegaCrit.Sts2.Core.Entities.Cards;
using MegaCrit.Sts2.Core.Entities.Players;
using MegaCrit.Sts2.Core.Runs;

namespace Sts2TasMod;

public static class SnapshotFactory
{
    internal const string GameVersion = "v0.111.1";

    public static Dictionary<string, object?> Capture()
    {
        var combat = CombatManager.Instance;
        if (combat is null || !combat.IsInProgress)
        {
            return RunFlow.OutOfCombat();
        }
        try
        {
            var state = combat.DebugOnlyGetState();
            var player = state?.Players.Count > 0 ? state.Players[0] : null;
            if (state is null || player?.PlayerCombatState is null)
            {
                return RunFlow.OutOfCombat();
            }
            var pcs = player.PlayerCombatState;
            if (!HandSelect.Active() && OverlayClicks.HasRewardUi())
            {
                var selectRun = RunManager.Instance?.DebugOnlyGetState();
                return RunFlow.SelectionFrame("combat", (selectRun?.CurrentActIndex ?? 0) + 1, selectRun?.ActFloor ?? 1, false);
            }
            var enemies = PlayerState.Enemies(state);
            var playPhase = ReadBool(combat, "IsPlayPhase") ?? pcs.Phase.ToString().Contains("Play", StringComparison.OrdinalIgnoreCase);
            var run = RunManager.Instance?.DebugOnlyGetState();
            var act = (run?.CurrentActIndex ?? 0) + 1;
            var floor = run?.ActFloor ?? 1;
            var architect = RunFlow.IsArchitect(run) || enemies.Any(enemy => (enemy["id"]?.ToString() ?? "").Contains("architect", StringComparison.OrdinalIgnoreCase));
            var snapshot = Base(architect || combat.IsOverOrEnding || !player.Creature.IsAlive ? "terminal" : "combat", act, floor,
                architect ? "architect" : playPhase ? "combat-play" : "combat", player);
            snapshot["hand"] = PlayerState.Cards(pcs.Hand.Cards);
            snapshot["draw_pile"] = PlayerState.Cards(pcs.DrawPile.Cards);
            snapshot["discard_pile"] = PlayerState.Cards(pcs.DiscardPile.Cards);
            snapshot["exhaust_pile"] = PlayerState.Cards(pcs.ExhaustPile.Cards);
            snapshot["enemies"] = enemies;
            snapshot["valid_actions"] = LegalActions(player, pcs.Hand, enemies, playPhase);
            var extras = (Dictionary<string, object?>)snapshot["extras"]!;
            extras["architect"] = architect;
            extras["act3_boss_cleared"] = architect || RunFlow.IsVictory();
            extras["victory"] = RunFlow.IsVictory();
            return snapshot;
        }
        catch (Exception ex)
        {
            GD.PrintErr($"Sts2TasMod combat snapshot skipped: {ex.Message}");
            return RunFlow.OutOfCombat();
        }
    }

    /// Shared envelope for every frame; callers fill piles, choices and actions.
    internal static Dictionary<string, object?> Base(string phase, int act, int floor, string screenId, Player? player)
    {
        return new Dictionary<string, object?>
        {
            ["game_version"] = GameVersion,
            ["mod_version"] = ModEntry.ModVersion,
            ["schema_version"] = 1,
            ["seed"] = "live",
            ["timestamp"] = DateTimeOffset.UtcNow.ToUnixTimeSeconds(),
            ["phase"] = phase,
            ["floor"] = floor,
            ["act"] = act,
            ["screen_id"] = screenId,
            ["player"] = PlayerState.Player(player),
            ["deck"] = PlayerState.Cards(player?.Deck.Cards),
            ["hand"] = Array.Empty<object>(),
            ["draw_pile"] = Array.Empty<object>(),
            ["discard_pile"] = Array.Empty<object>(),
            ["exhaust_pile"] = Array.Empty<object>(),
            ["enemies"] = Array.Empty<object>(),
            ["relics"] = PlayerState.Relics(player),
            ["potions"] = PlayerState.Potions(player),
            ["map_choices"] = Array.Empty<object>(),
            ["reward_choices"] = Array.Empty<object>(),
            ["shop_choices"] = Array.Empty<object>(),
            ["event_choices"] = Array.Empty<object>(),
            ["rest_choices"] = Array.Empty<object>(),
            ["valid_actions"] = Array.Empty<object>(),
            ["extras"] = new Dictionary<string, object?>
            {
                ["game_version"] = GameVersion,
                ["character"] = player?.Character.Id.Entry,
                ["room"] = PlayerState.RoomType(),
                ["ascension"] = PlayerState.Ascension(),
                ["reached_act3"] = act >= 3
            }
        };
    }

    public static int? ReadIntPublic(object? target, params string[] names)
    {
        return ReadInt(target, names);
    }

    private static List<Dictionary<string, object?>> LegalActions(Player player, CardPile hand, List<Dictionary<string, object?>> enemies, bool playPhase)
    {
        var actions = new List<Dictionary<string, object?>>();
        // Live: a card offered while earlier plays still resolved was re-sent on stale energy (EnergyCostTooHigh) and
        // the queued PlayCardAction ended Canceled; wait for the queue to drain before offering the next play.
        // An in-hand selection (Armaments) keeps the queue busy until it is answered, so it is always offered.
        if (!playPhase || (!HandSelect.Active() && RunManager.Instance?.ActionQueueSet is { IsEmpty: false }))
        {
            return actions;
        }
        for (var slot = 0; slot < hand.Cards.Count; slot++)
        {
            var card = hand.Cards[slot];
            if (!card.CanPlay(out _, out _))
            {
                continue;
            }
            if (card.TargetType.ToString() == "AnyEnemy")
            {
                actions.AddRange(LiveTargets(enemies).Select(target => Act("play_card", ("hand_slot", slot), ("target_slot", target))));
                continue;
            }
            actions.Add(Act("play_card", ("hand_slot", slot)));
        }
        actions.AddRange(PotionActions.Combat(player, enemies));
        actions.Add(Act("end_turn"));
        return actions;
    }

    internal static IEnumerable<int> LiveTargets(List<Dictionary<string, object?>> enemies)
    {
        return Enumerable.Range(0, enemies.Count).Where(target => Convert.ToInt32(enemies[target]["hp"]) > 0);
    }

    internal static Dictionary<string, object?> Act(string type, params (string Key, int Value)[] args)
    {
        return new Dictionary<string, object?>
        {
            ["action_type"] = type,
            ["args"] = args.ToDictionary(arg => arg.Key, arg => arg.Value)
        };
    }

    private static bool? ReadBool(object? target, params string[] names)
    {
        foreach (var name in names)
        {
            if (target?.GetType().GetProperty(name)?.GetValue(target) is bool flag)
            {
                return flag;
            }
        }
        return null;
    }

    private static int? ReadInt(object? target, params string[] names)
    {
        foreach (var name in names)
        {
            var value = target?.GetType().GetProperty(name)?.GetValue(target);
            if (value is int number)
            {
                return number;
            }
            if (value is IConvertible convertible)
            {
                try
                {
                    return convertible.ToInt32(null);
                }
                catch (Exception)
                {
                }
            }
        }
        return null;
    }
}
