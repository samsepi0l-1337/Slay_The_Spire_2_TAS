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
    private static readonly PotionLock Used = new();

    internal static IEnumerable<Dictionary<string, object?>> Combat(Player player, List<Dictionary<string, object?>> enemies)
    {
        if (!player.CanUseOrRemovePotions)
        {
            yield break;
        }
        var potions = player.Potions.ToList();
        for (var slot = 0; slot < potions.Count; slot++)
        {
            if (potions[slot].IsQueued || Used.Contains(potions[slot], System.Environment.TickCount64))
            {
                continue;
            }
            if (potions[slot].TargetType == TargetType.AnyEnemy)
            {
                foreach (var target in SnapshotFactory.LiveTargets(enemies))
                {
                    yield return Decisions.Act("use_potion", ("potion_slot", slot), ("target_slot", target));
                }
                continue;
            }
            yield return Decisions.Act("use_potion", ("potion_slot", slot));
        }
    }

    internal static IEnumerable<Dictionary<string, object?>> Discards(Player? player)
    {
        if (player is null || player.HasOpenPotionSlots || !player.CanUseOrRemovePotions)
        {
            return [];
        }
        return Enumerable.Range(0, player.Potions.Count()).Select(slot => Decisions.Act("discard_potion", ("potion_slot", slot)));
    }

    internal static void Apply(string actionType, int? potionSlot, int? targetSlot)
    {
        var player = PlayerState.LocalPlayer();
        var potion = potionSlot is int slot ? player?.Potions.ElementAtOrDefault(slot) : null;
        if (player is null || potion is null)
        {
            throw new InvalidOperationException($"{actionType} potion_slot={potionSlot} missing");
        }
        if (potion.IsQueued || Used.Contains(potion, System.Environment.TickCount64))
        {
            GD.Print($"Sts2TasMod {actionType} ignored, {potion.Id.Entry} already pending");
            return;
        }
        Used.Mark(potion, System.Environment.TickCount64);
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
