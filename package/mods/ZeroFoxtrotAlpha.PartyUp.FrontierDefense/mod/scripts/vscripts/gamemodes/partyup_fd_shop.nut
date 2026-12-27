// PartyUp's Frontier Defense: money and the shop.
//
// The shop itself is Northstar's. This gives it a place and opening hours, and pays the players.

global function PUFD_ShopInit
global function PUFD_ShopBuild
global function PUFD_ShopOpen
global function PUFD_ShopClose
global function PUFD_Pay
global function PUFD_RememberMoney
global function PUFD_GiveMoneyBack
global function PUFD_MoneySpent
global function PUFD_MoneyShared

struct Wallet
{
	int before = 0 // what they had when the wave began
	int spent = 0
	int shared = 0
}

struct
{
	table<string, Wallet> wallets // by player id, so leaving and coming back changes nothing
} file

void function PUFD_ShopInit()
{
	if ( !BoostStoreEnabled() )
		return
	SetBoostPurchaseCallback( OnBought )
	SetBoostRefundCallback( OnRefunded )
	SetTeamReserveInteractCallback( OnReserve )
}

Wallet function WalletOf( entity player )
{
	string id = player.GetUID()
	if ( !( id in file.wallets ) )
	{
		Wallet wallet
		file.wallets[ id ] <- wallet
	}
	return file.wallets[ id ]
}

void function PUFD_ShopBuild()
{
	if ( !BoostStoreEnabled() || GetBoostStores().len() > 0 )
		return
	vector spot = PUFD_ShopSpot()
	vector facing = VectorToAngles( spot - PUFD_HarvesterOrigin() )
	CreateBoostStoreLocation( TEAM_MILITIA, spot, < 0, facing.y, 0 > )
	print( "PartyUp: the shop stands " + int( Distance( spot, PUFD_HarvesterOrigin() ) ) + " units from the Harvester" )
}

void function PUFD_ShopOpen()
{
	if ( BoostStoreEnabled() )
		OpenBoostStores()
}

void function PUFD_ShopClose()
{
	if ( BoostStoreEnabled() )
		CloseBoostStores()
}

// Pays one player, with the game's own line about what it's for.
void function PUFD_Pay( entity player, string what, int amount )
{
	if ( !IsValid( player ) || amount <= 0 )
		return
	AddPlayerScore( player, what )
	if ( BoostStoreEnabled() )
		AddMoneyToPlayer( player, amount )
}

void function PUFD_RememberMoney()
{
	foreach ( entity player in GetPlayerArray() )
		WalletOf( player ).before = GetPlayerMoney( player )
}

// A wave that has to be done again starts with the same money.
void function PUFD_GiveMoneyBack()
{
	if ( !BoostStoreEnabled() )
		return
	foreach ( entity player in GetPlayerArray() )
	{
		int before = WalletOf( player ).before
		if ( GetPlayerMoney( player ) < before )
			SetMoneyForPlayer( player, before )
	}
}

int function PUFD_MoneySpent( entity player )
{
	return WalletOf( player ).spent
}

int function PUFD_MoneyShared( entity player )
{
	return WalletOf( player ).shared
}

void function OnBought( entity player, BoostStoreData data )
{
	WalletOf( player ).spent += data.cost

	string line = ""
	switch ( data.itemRef )
	{
		case "burnmeter_amped_weapons_permanent":
		case "burnmeter_amped_weapons":
			line = "fd_boughtAmpedWeapons"
			break
		case "burnmeter_arc_trap":
			line = "fd_boughtArcTrap"
			break
		case "burnmeter_instant_battery":
			line = "fd_boughtBattery"
			break
		case "burnmeter_core_overload":
			line = "fd_boughtCoreOverload"
			break
		case "burnmeter_harvester_shield":
			line = "fd_boughtHarvesterShield"
			break
		case "burnmeter_ap_turret_weapon":
		case "burnmeter_at_turret_weapon":
		case "burnmeter_ap_turret_weapon_infinite":
		case "burnmeter_at_turret_weapon_infinite":
			line = "fd_boughtSentryTurret"
			break
	}
	if ( line != "" )
		PlayFactionDialogueToPlayer( line, player )
}

void function OnRefunded( entity player, string itemRef )
{
}

void function OnReserve( entity player, string what, int amount )
{
	if ( what == "deposit" )
		WalletOf( player ).shared += amount
	else
		WalletOf( player ).shared -= amount
}