namespace Sts2TasMod;

/// Whether a rest site command waits for the option already chosen, Godot-free so it is unit-tested in
/// bridge/Sts2TasMod.Tests. NRestSiteButton.SelectOption grays every button out (NRestSiteRoom.DisableOptions) while the
/// option runs and EnableOptions brings them back when it is cancelled (Smith closed without a card) or a relic allows a
/// second option. Round 82: after Smith was closed the buttons were enabled again, but the remembered click kept every
/// command on 'rest waiting' until the 30-min restart limit. So we only wait while no button is enabled.
internal static class RestGate
{
    internal static bool Waiting(bool chose, bool anyButtonEnabled) => chose && !anyButtonEnabled;
}
