namespace Sts2TasMod;

/// Whether a combat frame offers actions, Godot-free so it is unit-tested in bridge/Sts2TasMod.Tests.
/// A card offered while earlier plays still resolved was re-sent on stale energy (EnergyCostTooHigh), so plays wait for
/// the action queue to drain. An in-hand selection is always answerable: it keeps the queue busy until answered (#14),
/// and start-of-turn selections (TyrannyPower.AfterPlayerTurnStart -> CardSelectCmd.FromHand) open before
/// CombatManager enters the play phase (round 54: REGENT sat 30 min after end_turn with no options).
internal static class CombatGate
{
    internal static bool Offers(bool playPhase, bool handSelect, bool queueBusy) =>
        handSelect || (playPhase && !queueBusy);
}
