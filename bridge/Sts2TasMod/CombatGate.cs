namespace Sts2TasMod;

/// What a combat frame offers, Godot-free so it is unit-tested in bridge/Sts2TasMod.Tests.
/// A card offered while earlier plays still resolved was re-sent on stale energy (EnergyCostTooHigh), so plays wait for
/// the action queue to drain and for the play phase. An open in-hand selection is always answerable: it keeps the queue
/// busy until answered (#14), and start-of-turn selections (TyrannyPower.AfterPlayerTurnStart -> CardSelectCmd.FromHand)
/// open before CombatManager enters the play phase (round 54: REGENT sat 30 min after end_turn with no options). While it
/// is open only selections are offered: CommandRunner sends every command to HandSelect, so plays, potions and end_turn
/// would only be mislabelled picks (PR #28 review).
internal static class CombatGate
{
    internal enum Offer { Nothing, HandSelect, Play }

    internal static Offer For(bool playPhase, bool handSelect, bool queueBusy) =>
        handSelect ? Offer.HandSelect
        : playPhase && !queueBusy ? Offer.Play
        : Offer.Nothing;

    /// One pick per hand card; with no card left the single pick confirms (HandSelect.Apply clicks confirm).
    internal static IEnumerable<int> HandSelectSlots(int handCount) => Enumerable.Range(0, Math.Max(1, handCount));
}
