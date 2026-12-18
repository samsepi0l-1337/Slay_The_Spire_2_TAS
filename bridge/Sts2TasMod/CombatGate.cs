namespace Sts2TasMod;

// Hand selection can precede play (Tyranny) and keeps the queue busy until answered.
// CommandRunner treats every command as a pick while it is open.
internal static class CombatGate
{
    internal enum Offer { Nothing, HandSelect, Play }

    internal static Offer For(bool playPhase, bool handSelect, bool queueBusy) =>
        handSelect ? Offer.HandSelect
        : playPhase && !queueBusy ? Offer.Play
        : Offer.Nothing;

    internal static IEnumerable<int> HandSelectSlots(int handCount) => Enumerable.Range(0, Math.Max(1, handCount));

    internal static List<Dictionary<string, object?>> HandSelection(Dictionary<string, object?> snapshot, int handCount)
    {
        // Rust validates every hand_slot against hand. Use the existing selection confirm when it is empty.
        if (handCount == 0)
        {
            snapshot["reward_choices"] = new[] { new { kind = "confirm", id = "CONFIRM" } };
            return [Decisions.Act("choose_reward", ("choice_slot", 0))];
        }
        return HandSelectSlots(handCount).Select(slot => Decisions.Act("play_card", ("hand_slot", slot))).ToList();
    }
}
