namespace Sts2TasMod;

/// Map open over a room with travel disabled, Godot-free so it is unit-tested in bridge/Sts2TasMod.Tests.
/// Rounds 47 and 58: a leave_room from the previous room's frame reached the next room while it loaded, clicked a
/// proceed button and opened the map. NMapScreen keeps travel off until the treasure chest is opened, so the map showed
/// no travelable node and the run sat until the 30-min restart limit. The map is stranded when it is open, the last
/// travel finished (RunManager clears IsTraveling after EnterRoom), travel is off, our own travel click is older than
/// RunFlow's 5 s guard, and the room behind it has choices; closing it shows that room again.
internal static class StrandedMap
{
    internal const long TravelGuardMs = 5000;

    internal static bool Is(bool mapOpen, bool traveling, bool travelEnabled, long sinceTravelMs, bool roomHasChoices) =>
        mapOpen && !traveling && !travelEnabled && sinceTravelMs >= TravelGuardMs && roomHasChoices;

    /// Longest time after our own travel click that IsTraveling alone keeps commands on hold, in case it is never cleared.
    internal const long TravelHoldMs = 15000;

    /// Rounds 47, 58, 67: a leave_room built from the room we just left arrived while the next room loaded and clicked
    /// that room's proceed again, opening the map (shop: "You can only trigger the merchant transition in a merchant
    /// room", then a map flagged open through the next fight). Until the travel settles (RunManager clears IsTraveling
    /// after EnterRoom; at least the 5 s guard, at most 15 s) room commands are dropped and frames offer nothing.
    internal static bool TravelSettling(bool traveling, long sinceTravelMs) =>
        sinceTravelMs < TravelGuardMs || (traveling && sinceTravelMs < TravelHoldMs);
}
