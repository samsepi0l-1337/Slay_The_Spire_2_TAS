using Sts2TasMod;
using Xunit;

public class RestGateTests
{
    [Fact]
    public void WaitsWhileTheChosenOptionRuns()
    {
        Assert.True(RestGate.Waiting(chose: true, anyButtonEnabled: false));
    }

    [Fact]
    public void ChoosesAgainOnceTheButtonsComeBack()
    {
        // Round 82: Smith closed without a card re-enabled the buttons; waiting forever stalled the run.
        Assert.False(RestGate.Waiting(chose: true, anyButtonEnabled: true));
        Assert.False(RestGate.Waiting(chose: false, anyButtonEnabled: true));
        Assert.False(RestGate.Waiting(chose: false, anyButtonEnabled: false));
    }
}
