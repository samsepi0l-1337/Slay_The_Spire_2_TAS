using System.Reflection;
using Godot;
using MegaCrit.Sts2.Core.Entities.Merchant;
using MegaCrit.Sts2.Core.Models;
using MegaCrit.Sts2.Core.Nodes;
using MegaCrit.Sts2.Core.Nodes.Rooms;
using MegaCrit.Sts2.Core.Nodes.Screens.TreasureRoomRelic;

namespace Sts2TasMod;

/// Learnable rest / shop / treasure choices, mirroring MegaCrit AutoSlay room handlers:
/// rest = NRestSiteButton.Option, shop = MerchantEntry.OnTryPurchaseWrapper, treasure = Chest then relic holders.
internal static class RoomChoices
{
    internal sealed record World(string Phase, List<Dictionary<string, object?>> Choices, List<Dictionary<string, object?>> Actions);

    internal static World? Capture()
    {
        if (Shown(NRestSiteRoom.Instance) is NRestSiteRoom rest)
        {
            var choices = RestOptions(rest);
            // The game has no "leave" before an option is used: offer options until the proceed button unlocks, then only leave.
            List<Dictionary<string, object?>> actions = rest.ProceedButton is { IsEnabled: true }
                ? []
                : choices.Select((c, i) => (c, i)).Where(p => (bool)p.c["enabled"]!).Select(p => Action("choose_rest_option", "choice_slot", p.i)).ToList();
            if (actions.Count == 0)
            {
                actions.Add(Leave());
            }
            return new World("rest", choices, actions);
        }
        if (Shown(NRun.Instance?.MerchantRoom) is NMerchantRoom shop)
        {
            var entries = ShopEntries(shop);
            var choices = entries.Select(ShopChoice).ToList();
            // Potions need a free slot (log: 'shop buy 11 ATTACK_POTION' twice with full slots, nothing bought);
            // discard_potion is offered alongside so a slot can be freed first.
            var potionRoom = PlayerState.LocalPlayer()?.HasOpenPotionSlots ?? false;
            var actions = entries.Select((e, i) => (e, i))
                .Where(p => p.e.IsStocked && p.e.EnoughGold && (potionRoom || p.e is not MerchantPotionEntry))
                .Select(p => Action("shop_buy", "item_slot", p.i)).ToList();
            actions.Add(Leave());
            return new World("shop", choices, actions);
        }
        if (Shown(NRun.Instance?.TreasureRoom) is NTreasureRoom treasure)
        {
            var plan = TreasurePlan.Choices(ChestOpened(treasure), RelicHolders(treasure).Select(RelicId));
            var choices = plan.Select(c => new Dictionary<string, object?> { ["kind"] = c.Kind, ["id"] = c.Id }).ToList();
            var actions = choices.Select((_, i) => Action("choose_reward", "choice_slot", i)).ToList();
            if (TreasurePlan.OffersLeave(plan, RelicsPending(treasure)))
            {
                actions.Add(Leave());
            }
            return new World("treasure", choices, actions);
        }
        return null;
    }

    internal static bool Apply(string actionType, int? slot)
    {
        if (Shown(NRun.Instance?.MerchantRoom) is NMerchantRoom shop)
        {
            if (actionType == "shop_buy" && slot is int item)
            {
                Buy(shop, item);
            }
            else
            {
                LeaveShop(shop);
            }
            return true;
        }
        if (Shown(NRun.Instance?.TreasureRoom) is NTreasureRoom treasure)
        {
            Treasure(treasure, actionType == "leave_room" ? null : slot);
            return true;
        }
        return false;
    }

    internal static List<Dictionary<string, object?>> RestOptions(NRestSiteRoom rest)
    {
        var list = new List<Dictionary<string, object?>>();
        foreach (var option in rest.Options)
        {
            list.Add(new Dictionary<string, object?> { ["kind"] = "rest", ["id"] = option.OptionId, ["enabled"] = option.IsEnabled });
        }
        return list;
    }

    private static List<MerchantEntry> ShopEntries(NMerchantRoom shop)
    {
        var inventory = shop.Room.GetLocalInventory();
        var entries = new List<MerchantEntry>();
        entries.AddRange(inventory.CardEntries);
        entries.AddRange(inventory.RelicEntries);
        entries.AddRange(inventory.PotionEntries);
        if (inventory.CardRemovalEntry is MerchantCardRemovalEntry removal)
        {
            entries.Add(removal);
        }
        return entries;
    }

    private static Dictionary<string, object?> ShopChoice(MerchantEntry entry)
    {
        var (kind, id) = entry switch
        {
            MerchantCardEntry card => ("card", (entry.IsStocked ? CardOf(card)?.Id.Entry : null) ?? "SOLD"),
            MerchantRelicEntry relic => ("relic", relic.Model?.Id.Entry ?? "SOLD"),
            MerchantPotionEntry potion => ("potion", potion.Model?.Id.Entry ?? "SOLD"),
            _ => ("removal", "CARD_REMOVAL")
        };
        return new Dictionary<string, object?>
        {
            ["kind"] = kind, ["id"] = id, ["cost"] = entry.Cost, ["stocked"] = entry.IsStocked, ["affordable"] = entry.EnoughGold
        };
    }

    private static CardModel? CardOf(MerchantCardEntry entry)
    {
        var result = entry.CreationResult;
        return result?.GetType().GetProperty("Card")?.GetValue(result) as CardModel;
    }

    private static void Buy(NMerchantRoom shop, int slot)
    {
        var entries = ShopEntries(shop);
        if (slot < 0 || slot >= entries.Count || !entries[slot].IsStocked || !entries[slot].EnoughGold)
        {
            GD.Print($"Sts2TasMod shop slot {slot} unavailable");
            return;
        }
        if (!shop.Inventory.IsOpen)
        {
            shop.OpenInventory();
        }
        var inventory = shop.Room.GetLocalInventory();
        var bought = ShopChoice(entries[slot]);
        _ = entries[slot] is MerchantCardRemovalEntry removal
            ? removal.OnTryPurchaseWrapper(inventory, false, true)
            : entries[slot].OnTryPurchaseWrapper(inventory);
        GD.Print($"Sts2TasMod shop buy {slot} {bought["kind"]} {bought["id"]} cost={bought["cost"]}");
    }

    private static void LeaveShop(NMerchantRoom shop)
    {
        if (shop.Inventory.IsOpen && Nodes.FindType(shop, "NBackButton") is Node back && (Nodes.ClickControl(back) || Nodes.ForceClickRaw(back)))
        {
            GD.Print("Sts2TasMod shop close inventory");
            return;
        }
        shop.ProceedButton?.ForceClick();
        GD.Print("Sts2TasMod shop leave");
    }

    private static void Treasure(NTreasureRoom room, int? slot)
    {
        var holders = RelicHolders(room);
        if (slot is not null && !ChestOpened(room) && room.GetNodeOrNull<Node>("Chest") is Node chest)
        {
            _ = Nodes.ClickControl(chest) || Nodes.ForceClickRaw(chest);
            GD.Print("Sts2TasMod treasure open chest");
            return;
        }
        if (slot is int index && index >= 0 && index < holders.Count)
        {
            _ = Nodes.ClickControl(holders[index]) || Nodes.ForceClickRaw(holders[index]);
            GD.Print($"Sts2TasMod treasure relic {RelicId(holders[index])}");
            return;
        }
        room.ProceedButton?.ForceClick();
        GD.Print("Sts2TasMod treasure proceed");
    }

    /// Relic holders exist (enabled, visible) before the chest opens but have no model yet; reading it threw
    /// "Model was accessed before it was set" on every frame (live: 1245 failed snapshots, nothing offered).
    private static List<NTreasureRoomRelicHolder> RelicHolders(NTreasureRoom room)
    {
        return Nodes.FindAll(room, "NTreasureRoomRelicHolder").OfType<NTreasureRoomRelicHolder>()
            .Where(holder => holder.IsEnabled && holder.Visible && RelicId(holder) is not null).ToList();
    }

    private static bool RelicsPending(NTreasureRoom room)
    {
        return ChestOpened(room) && Nodes.FindAll(room, "NTreasureRoomRelicHolder").OfType<NTreasureRoomRelicHolder>()
            .Any(holder => holder.IsEnabled && holder.Visible && RelicId(holder) is null);
    }

    private static string? RelicId(NTreasureRoomRelicHolder holder)
    {
        try
        {
            return holder.Relic?.Model?.Id.Entry;
        }
        catch (InvalidOperationException)
        {
            return null;
        }
    }

    /// NTreasureRoom._hasChestBeenOpened (set by OpenChest after the Chest button is released); if a game update renames
    /// it, relics with a model mean the chest is open.
    private static bool ChestOpened(NTreasureRoom room)
    {
        var field = room.GetType().GetField("_hasChestBeenOpened", BindingFlags.Instance | BindingFlags.NonPublic);
        return field is null ? RelicHolders(room).Count > 0 : field.GetValue(room) is true;
    }

    private static Dictionary<string, object?> Action(string type, string key, int slot)
    {
        return new Dictionary<string, object?> { ["action_type"] = type, ["args"] = new Dictionary<string, int> { [key] = slot } };
    }

    private static Dictionary<string, object?> Leave()
    {
        return new Dictionary<string, object?> { ["action_type"] = "leave_room", ["args"] = new Dictionary<string, int>() };
    }

    private static Node? Shown(Node? node)
    {
        return node is CanvasItem canvas && canvas.IsInsideTree() && canvas.IsVisibleInTree() ? node : null;
    }
}
