# Decision playbook

Every decision the agent learns, what the bridge exposes and how it is applied. Menu navigation stays scripted (not a
learning target). Reference handlers: MegaCrit `AutoSlay` (`CombatRoomHandler`, `RewardsScreenHandler`, `ShopRoomHandler`,
`RestSiteRoomHandler`, `TreasureRoomHandler`, `MapScreenHandler`) in sts2.dll v0.111.1.

| Screen | Options exposed (learned) | Applied via |
| --- | --- | --- |
| Main menu / character select | none; pipe `{"character": X}` picks the button, locked → IRONCLAD, ascension forced to 0 | `NCharacterSelectButton.Select()`, `ConfirmButton` |
| Combat | each playable card × live target, each potion × target (not queued / used in the last 3 s), `end_turn`; nothing while `RunManager.ActionQueueSet` is still resolving earlier plays or outside the play phase (an open in-hand selection, including start-of-turn ones such as Tyranny, offers only one pick per hand card) | `PlayCardAction`, `PotionModel.EnqueueManualUse`, `PlayerCmd.EndTurn` |
| In-combat pile select (`NCombatPileCardSelectScreen`) | each card (press toggles) + `confirm` once `%Confirm` is enabled | holder Pressed, `%Confirm` |
| Hand select (Armaments, Tyranny at turn start, etc.) | one `play_card` per hand slot, or a single `choose_reward` for `confirm` when empty | `HandSelect` press + `%SelectModeConfirmButton` |
| Rewards list | each unclaimed reward button (gold/potion/card/relic) + proceed (skip the rest); a proceeded screen instance is never offered again (the game builds a new one per rewards set), and reward buttons are offered only while `RewardsSetSynchronizer` has an open rewards set (proceed always) | `NRewardButton` click, `NProceedButton` |
| Card reward | each offered card + skip | `NCardHolder` Pressed, `UI/RewardAlternatives` |
| Deck select (shop removal, rest SMITH, transform, events) | each card in the grid + skip when the screen allows it | holder Pressed, then preview confirm |
| Potion slots full | `discard_potion` per slot out of combat | `PotionModel.Discard()` |
| Map | each travelable node with its type (monster/elite/rest/shop/treasure/unknown/boss/ancient) (until a travel settles, at least 5 s and while `IsTraveling` up to 15 s, frames offer nothing and room commands are dropped; a map left open over a room with choices while travel is off is closed so the room is played: `StrandedMap`) | `NMapScreen.TravelToMapCoord`, `NMapScreen.Close` |
| Rest site | each enabled option (HEAL, SMITH, LIFT, DIG, ...); `leave_room` only after an option was used; commands wait only while every option button is grayed out, so a cancelled Smith can choose again (`RestGate`) | `NRestSiteButton` click / `RestSiteSynchronizer.ChooseLocalOption`, `ProceedButton` |
| Shop | each stocked, affordable entry (card/relic/potion/card removal; potions only with a free slot), `leave_room` | `MerchantEntry.OnTryPurchaseWrapper`, `NBackButton` + `ProceedButton` |
| Treasure | `chest` until `_hasChestBeenOpened`, then each relic holder that has a model, then only `leave_room` | `Chest` click, `NTreasureRoomRelicHolder` click, `ProceedButton` |
| Neow pack choice | each pack (`bundle`, id = its card ids) | `NCardBundle.Hitbox` click, then `%Confirm` |
| Relic choice (`NChooseARelicSelection`) | each relic + skip | `NRelicBasicHolder` click, `NChoiceSelectionSkipButton` |
| Event / Neow | each option button | `NEventRoom` option buttons, ancient dialogue advance |
| Crystal Sphere event | each hidden cell (`X,Y`) until the proceed button enables, then `confirm` (proceed) | `NCrystalSphereCell` `Released` signal, `%ProceedButton` |
| Game over / victory | none; tracker scores the run, curriculum rotates | `NGameOverContinueButton` |
