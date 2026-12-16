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
}
