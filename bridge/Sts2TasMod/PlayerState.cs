using MegaCrit.Sts2.Core.Combat;
using MegaCrit.Sts2.Core.Entities.Cards;
using MegaCrit.Sts2.Core.Entities.Creatures;
using MegaCrit.Sts2.Core.Entities.Players;
using MegaCrit.Sts2.Core.Models;
using MegaCrit.Sts2.Core.MonsterMoves.Intents;
using MegaCrit.Sts2.Core.Runs;

namespace Sts2TasMod;

/// Raw observations only: cards are ids (+upgraded), never hand-written damage/block, so the learner
/// has to discover card value from win/loss returns. Enemy intents/powers are game state, not card knowledge.
internal static class PlayerState
{
    internal static Player? LocalPlayer()
    {
        try
        {
            var run = RunManager.Instance?.DebugOnlyGetState();
            return run?.Players.Count > 0 ? run.Players[0] : null;
        }
        catch (Exception)
        {
            return null;
        }
    }

    internal static Dictionary<string, object?> Player(Player? player)
    {
        var pcs = player?.PlayerCombatState;
        var creature = player?.Creature;
        return new Dictionary<string, object?>
        {
            ["hp"] = creature?.CurrentHp ?? 0,
            ["max_hp"] = creature?.MaxHp ?? 0,
            ["energy"] = pcs?.Energy ?? 0,
            ["max_energy"] = pcs?.MaxEnergy ?? player?.MaxEnergy ?? 0,
            ["block"] = creature?.Block ?? 0,
            ["gold"] = player?.Gold ?? 0,
            ["character"] = player?.Character.Id.Entry,
            ["powers"] = Powers(creature),
            ["resources"] = new Dictionary<string, object?>
            {
                ["stars"] = pcs?.Stars ?? 0,
                ["orb_slots"] = pcs?.OrbQueue.Capacity ?? 0,
                ["orbs"] = pcs?.OrbQueue.Orbs.Select(orb => orb.Id.Entry).ToList() ?? [],
                ["osty_hp"] = player?.Osty?.CurrentHp ?? 0
            }
        };
    }

    internal static List<Dictionary<string, object?>> Cards(IEnumerable<CardModel>? cards)
    {
        return cards?.Select(Card).ToList() ?? [];
    }

    internal static Dictionary<string, object?> Card(CardModel card)
    {
        return new Dictionary<string, object?> { ["id"] = card.Id.Entry, ["name"] = card.Id.Entry, ["upgraded"] = card.IsUpgraded };
    }

    internal static List<Dictionary<string, object?>> Relics(Player? player)
    {
        return player?.Relics.Select(relic => new Dictionary<string, object?> { ["id"] = relic.Id.Entry }).ToList() ?? [];
    }

    internal static List<Dictionary<string, object?>> Potions(Player? player)
    {
        return player?.Potions.Select(potion => new Dictionary<string, object?>
        {
            ["id"] = potion.Id.Entry, ["target"] = potion.TargetType.ToString()
        }).ToList() ?? [];
    }

    internal static List<Dictionary<string, object?>> Enemies(CombatState state)
    {
        var creatures = state.HittableEnemies.Any() ? state.HittableEnemies : state.Enemies;
        var targets = state.Players.Select(p => p.Creature).ToList();
        return creatures.Select((creature, slot) => Enemy(creature, slot, targets)).ToList();
    }

    internal static string? RoomType()
    {
        try
        {
            return RunManager.Instance?.DebugOnlyGetState()?.CurrentRoom?.RoomType.ToString().ToLowerInvariant();
        }
        catch (Exception)
        {
            return null;
        }
    }

    internal static int Ascension()
    {
        try
        {
            return RunManager.Instance?.DebugOnlyGetState()?.AscensionLevel ?? 0;
        }
        catch (Exception)
        {
            return 0;
        }
    }

    private static Dictionary<string, object?> Enemy(Creature creature, int slot, List<Creature> targets)
    {
        var intents = creature.Monster?.NextMove.Intents ?? [];
        var damage = 0;
        try
        {
            damage = intents.OfType<AttackIntent>().Sum(intent => intent.GetTotalDamage(targets, creature));
        }
        catch (Exception)
        {
            damage = 0;
        }
        return new Dictionary<string, object?>
        {
            ["id"] = creature.Monster?.Id.Entry ?? $"enemy-{slot}",
            ["slot"] = slot,
            ["hp"] = creature.CurrentHp,
            ["max_hp"] = creature.MaxHp,
            ["block"] = creature.Block,
            ["intent"] = intents.FirstOrDefault()?.IntentType.ToString().ToLowerInvariant() ?? "unknown",
            ["intent_damage"] = damage,
            ["powers"] = Powers(creature)
        };
    }

    private static List<Dictionary<string, object?>> Powers(Creature? creature)
    {
        return creature?.Powers.Select(power => new Dictionary<string, object?>
        {
            ["id"] = power.Id.Entry, ["amount"] = power.Amount
        }).ToList() ?? [];
    }
}
