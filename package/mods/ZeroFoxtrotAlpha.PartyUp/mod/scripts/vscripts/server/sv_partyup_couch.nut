untyped
// Split screen: player one changes the loadouts of somebody else on their screen, with the game's own
// pages in the lobby.
//
// Their menus say who it's for first. Only somebody who knows that player's code can: it's made up for
// every match, and nobody but the PC they play on has it. From then on the game's commands for loadouts
// change that player's, until player one is done. Everything else those pages can do, like buying, would
// be with player one's own credits, so it isn't done at all.

global function PartyUp_CouchServerInit

const float COUCH_AFTER = 1.0

struct
{
	table<entity, entity> whose
	bool wrapped = false
} file

void function PartyUp_CouchServerInit()
{
	if ( IsLobby() )
		AddClientCommandCallback( "PartyUp_For", PartyUp_CC_For )
	AddClientCommandCallback( "PartyUp_Gone", PartyUp_CC_Gone )
	AddCallback_OnClientDisconnected( PartyUp_CouchLeaves )
	AddCallback_OnClientConnecting( PartyUp_CouchTwice )
}

// The match keeps loadouts, money and scores by a player's number. Northstar turns away a second one with the
// same, but a launch option can turn that off. Nobody gets somebody else's things then either.
void function PartyUp_CouchTwice( entity player )
{
	if ( !PartyUp_RelayHosting() || player.GetUID() == "" )
		return
	foreach ( entity other in GetPlayerArray() )
	{
		if ( other != player && other.GetUID() == player.GetUID() )
		{
			print( "PartyUp: two players with the same account, so the second one can't join" )
			NSDisconnectPlayer( player, "Authentication Failed: somebody in this match already uses your EA account" )
			return
		}
	}
}

// Somebody from another PC is gone. Whoever sits next to them plays through the same connection.
void function PartyUp_CouchLeaves( entity player )
{
	string code = PartyUp_UserInfo( player, "party_code" )
	if ( PartyUp_RelayHosting() && code.len() >= 16 )
		thread PartyUp_CouchGoesToo( code )
}

string function PartyUp_UserInfo( entity player, string name )
{
	return expect string( player.GetUserInfoString( name ) )
}

void function PartyUp_CouchGoesToo( string code )
{
	wait COUCH_AFTER // at the end of a map, everybody goes, and they're back for the next
	array<entity> couch
	foreach ( entity other in GetPlayerArray() )
	{
		if ( !IsValid( other ) )
			continue
		if ( PartyUp_UserInfo( other, "party_code" ) == code )
			return // they're back already
		if ( PartyUp_UserInfo( other, "party_with" ) == code )
			couch.append( other )
	}
	foreach ( entity other in couch )
		NSDisconnectPlayer( other, "The player next to you left." )
}

entity function PartyUp_ByCode( entity asks, array<string> args )
{
	if ( !PartyUp_RelayHosting() || args.len() != 1 || args[ 0 ].len() < 16 )
		return null
	foreach ( entity other in GetPlayerArray() )
	{
		if ( IsValid( other ) && other != asks && other.GetUserInfoString( "party_code", "" ) == args[ 0 ] )
			return other
	}
	return null
}

// PartyUp_Gone <code>: that player's copy is closed. Without this they'd stand around until the match
// notices that nothing comes from them any more.
bool function PartyUp_CC_Gone( entity player, array<string> args )
{
	entity other = PartyUp_ByCode( player, args )
	if ( other != null )
		NSDisconnectPlayer( other, "" )
	return true
}

// PartyUp_For <code>, or 0 for their own again. Answers with the code once it's so.
bool function PartyUp_CC_For( entity player, array<string> args )
{
	if ( player in file.whose )
		delete file.whose[ player ]
	entity other = PartyUp_ByCode( player, args )
	if ( other != null )
	{
		PartyUp_WrapCommands()
		file.whose[ player ] <- other
		ServerToClientStringCommand( player, "partyup_for " + args[ 0 ] )
	}
	return true
}

// Only when somebody needs it.
void function PartyUp_WrapCommands()
{
	if ( file.wrapped )
		return
	file.wrapped = true
	array<string> names = [ "SetPersistentLoadoutValue", "SwapSecondaryAndWeapon3PersistentLoadoutData", "RequestPilotLoadout", "RequestTitanLoadout",
		"SetBurnCardPersistenceSlot", "SetCallsignIcon", "SetCallsignCard", "SetFactionChoicePersistenceSlot",
		"BuyItem", "BuyTicket", "ClearNewStatus", "UseDoubleXP", "UnlockRandomLoot", "StoreSetNewItemStatus", "SetHasSeenStore", "GenUp" ]
	foreach ( string name in names )
	{
		if ( !( name in svGlobal.clientCommandCallbacks ) )
			continue
		bool functionref( entity, array<string> ) was = svGlobal.clientCommandCallbacks[ name ]
		svGlobal.clientCommandCallbacks[ name ] = bool function( entity player, array<string> args ) : ( name, was )
		{
			if ( !( player in file.whose ) )
				return was( player, args )
			return PartyUp_ForSomebody( name, was, file.whose[ player ], args )
		}
	}
}

bool function PartyUp_ForSomebody( string name, bool functionref( entity, array<string> ) was, entity other, array<string> args )
{
	if ( !IsValid( other ) )
		return true // they left, and it's not for player one either
	switch ( name )
	{
		case "SetPersistentLoadoutValue":
			if ( args.len() < 4 )
				return true
			string value = args[ 3 ]
			for ( int i = 4; i < args.len(); i++ ) // names can have spaces
				value += " " + args[ i ]
			if ( PartyUp_SetLoadout( other, args[ 0 ], PartyUp_Index( args[ 1 ] ), args[ 2 ], value == "null" ? "" : value ) )
				thread UpdateCachedLoadouts()
			return true
		case "SwapSecondaryAndWeapon3PersistentLoadoutData":
		case "RequestPilotLoadout":
		case "RequestTitanLoadout":
			return was( other, args )
	}
	return true
}
