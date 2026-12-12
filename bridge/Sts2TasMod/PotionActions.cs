using Godot;
using MegaCrit.Sts2.Core.Combat;
using MegaCrit.Sts2.Core.Entities.Cards;
using MegaCrit.Sts2.Core.Entities.Creatures;
using MegaCrit.Sts2.Core.Entities.Players;

namespace Sts2TasMod;

/// Potion use (combat) and discard (when slots are full, so a new potion reward can be taken).
/// Use mirrors MegaCrit AutoSlay CombatRoomHandler: PotionModel.EnqueueManualUse(target).
internal static class PotionActions
{
    /// The game sets IsQueued only after the synchronizer runs, so the frame written right after a use still lists
    /// the potion. Remember used potions briefly so they are neither offered nor applied twice.
    private const long UseLockMs = 3000;
    private static readonly Dictionary<object, long> Used = new(ReferenceEqualityComparer.Instance);

    internal static bool RecentlyUsed(object potion)
    {
        return Used.TryGetValue(potion, out var at) && System.Environment.TickCount64 - at < UseLockMs;
    }

    private static void MarkUsed(object potion)
    {
        var now = System.Environment.TickCount64;
        foreach (var stale in Used.Where(entry => now - entry.Value >= UseLockMs).Select(entry => entry.Key).ToList())
        {
            Used.Remove(stale);
        }
        Used[potion] = now;
    }

    internal static IEnumerable<Dictionary<string, object?>> Combat(Player player, List<Dictionary<string, object?>> enemies)
    {
        if (!player.CanUseOrRemovePotions)
        {
            yield break;
        }
        var potions = player.Potions.ToList();
        for (var slot = 0; slot < potions.Count; slot++)
        {
            if (potions[slot].IsQueued || RecentlyUsed(potions[slot]))
            {
                continue;
            }
            if (potions[slot].TargetType == TargetType.AnyEnemy)
            {
                foreach (var target in SnapshotFactory.LiveTargets(enemies))
                {
                    yield return SnapshotFactory.Act("use_potion", ("potion_slot", slot), ("target_slot", target));
                }
                continue;
            }
            yield return SnapshotFactory.Act("use_potion", ("potion_slot", slot));
        }
    }

    internal static IEnumerable<Dictionary<string, object?>> Discards(Player? player)
    {
        if (player is null || player.HasOpenPotionSlots || !player.CanUseOrRemovePotions)
        {
            return [];
        }
        return Enumerable.Range(0, player.Potions.Count()).Select(slot => SnapshotFactory.Act("discard_potion", ("potion_slot", slot)));
    }

    internal static void Apply(string actionType, int? potionSlot, int? targetSlot)
    {
        var player = PlayerState.LocalPlayer();
        var potion = potionSlot is int slot ? player?.Potions.ElementAtOrDefault(slot) : null;
        if (player is null || potion is null)
        {
            throw new InvalidOperationException($"{actionType} potion_slot={potionSlot} missing");
        }
        if (potion.IsQueued || RecentlyUsed(potion))
        {
            GD.Print($"Sts2TasMod {actionType} ignored, {potion.Id.Entry} already pending");
            return;
        }
        MarkUsed(potion);
        if (actionType == "discard_potion")
        {
            potion.Discard();
            GD.Print($"Sts2TasMod discard potion {potion.Id.Entry}");
            return;
        }
        var target = Target(potion.TargetType, targetSlot);
        potion.EnqueueManualUse(target);
        GD.Print($"Sts2TasMod use potion {potion.Id.Entry} target={targetSlot}");
    }

    private static Creature? Target(TargetType type, int? targetSlot)
    {
        var state = CombatManager.Instance?.DebugOnlyGetState();
        if (state is null)
        {
            return null;
        }
        return type switch
        {
            TargetType.AnyEnemy => targetSlot is int slot ? state.HittableEnemies.ElementAtOrDefault(slot) : null,
            TargetType.AnyAlly or TargetType.AnyPlayer or TargetType.Self => state.PlayerCreatures.FirstOrDefault(c => c.IsAlive),
            _ => null
        };
    }
}
