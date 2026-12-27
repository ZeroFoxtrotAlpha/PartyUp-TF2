untyped
// Party members' own loadouts in a private match, on the PC that hosts it.
//
// Members join through Steam, without Northstar's sign-in, so this match only has stand-in data for
// them: a new player's loadouts, at level 1. Their PartyUp already gave their loadouts to ours over
// Steam, under a code. Their game shows the same code when it connects, so this puts the right ones
// on each player before they spawn. Members on an older PartyUp send them with commands instead.
//
// The game's own SetPersistentLoadoutValue would refuse anything above level 1. This only skips that
// check: the loadout, slot and property have to be real, and a weapon, kit or anything else with a
// name has to exist here, so a bad value can't break the match.
//
// All of it only works while PartyUp hosts for the party (nobody has to sign in, and the match isn't
// in the server list), and then only party members can connect.

global function PartyUp_ServerInit
global function PartyUp_RelayHosting
global function PartyUp_SetLoadout

const float MEMBERS_TICK = 0.5
const float MEMBERS_IDLE = 2.0
const int NAME_MOST = 40 // the player data has room for 42 letters

struct
{
	table<string, bool> told // codes already written to the log
	bool functionref( entity player, array<string> args ) setProgression
} file

void function PartyUp_ServerInit()
{
	AddClientCommandCallback( "PartyUp_Loadout", PartyUp_CC_Loadout )
	AddClientCommandCallback( "PartyUp_Loadouts", PartyUp_CC_Loadouts )
	AddCallback_OnClientConnected( PartyUp_MemberConnected )
	if ( "ns_progression" in svGlobal.clientCommandCallbacks )
	{
		file.setProgression = svGlobal.clientCommandCallbacks[ "ns_progression" ]
		svGlobal.clientCommandCallbacks[ "ns_progression" ] = PartyUp_CC_Progression
	}
	thread PartyUp_MembersThink()
}

// Northstar's "lock what I haven't unlocked" setting, which every game tells the match on each map.
// Their stand-in data is a new player's, so it would lock nearly everything and take it off them.
bool function PartyUp_CC_Progression( entity player, array<string> args )
{
	if ( PartyUp_RelayHosting() && IsValid( player ) && !NSIsPlayerLocalPlayer( player ) )
		return file.setProgression( player, [ "0" ] )
	return file.setProgression( player, args )
}

bool function PartyUp_RelayHosting()
{
	return GetConVarBool( "ns_auth_allow_insecure" ) && !GetConVarBool( "ns_report_server_to_masterserver" )
}

// ---------------------------------------------------------------- the ones that came over Steam

// In a match: right before they spawn for the first time.
void function PartyUp_MemberConnected( entity player )
{
	if ( PartyUp_RelayHosting() )
		PartyUp_GiveLoadouts( player )
}

// The lobby doesn't say when someone is in, and a code can arrive a moment after they do.
void function PartyUp_MembersThink()
{
	for ( ;; )
	{
		bool hosting = PartyUp_RelayHosting()
		if ( hosting )
		{
			foreach ( entity player in GetPlayerArray() )
			{
				if ( IsValid( player ) && PartyUp_GiveLoadouts( player ) && !IsLobby() )
					PartyUp_WearLoadouts( player )
			}
		}
		wait( hosting ? MEMBERS_TICK : MEMBERS_IDLE )
	}
}

string function PartyUp_ReadMember( string code )
{
	#if PARTYUP
		return PartyUp_MemberLoadouts( code )
	#else
		return ""
	#endif
}

// True if they were put on just now.
bool function PartyUp_GiveLoadouts( entity player )
{
	string code = expect string( player.GetUserInfoString( "party_code", "" ) )
	if ( code == "" )
		return false
	if ( player.GetPersistentVarAsInt( "initializedVersion" ) < PERSISTENCE_INIT_VERSION || player.GetPersistentVarAsInt( PARTY_LOADOUTS_IN ) != 0 )
		return false
	string text = PartyUp_ReadMember( code )
	if ( text == "" )
		return false

	array<string> values = split( text, " " )
	array<string> pilotProps = PartyUp_PilotProps()
	array<string> titanProps = PartyUp_TitanProps()
	int pilots = NUM_PERSISTENT_PILOT_LOADOUTS * pilotProps.len()
	int titans = NUM_PERSISTENT_TITAN_LOADOUTS * titanProps.len()
	if ( text.find( PartyUp_LoadoutsHead() ) != 0 || values.len() != PARTY_LOADOUTS_HEAD + pilots + titans )
	{
		if ( !( code in file.told ) )
			printt( "[Party] A member's loadouts have a different shape than this match's, so their game sends them itself." )
		file.told[ code ] <- true
		return false
	}

	int at = PARTY_LOADOUTS_HEAD
	int refused = 0
	for ( int i = 0; i < NUM_PERSISTENT_PILOT_LOADOUTS; i++ )
	{
		foreach ( string prop in pilotProps )
		{
			if ( !PartyUp_SetLoadout( player, "pilot", i, prop, PartyUp_UnescapeValue( values[ at ] ) ) )
				refused++
			at++
		}
	}
	for ( int i = 0; i < NUM_PERSISTENT_TITAN_LOADOUTS; i++ )
	{
		foreach ( string prop in titanProps )
		{
			if ( !PartyUp_SetLoadout( player, "titan", i, prop, PartyUp_UnescapeValue( values[ at ] ) ) )
				refused++
			at++
		}
	}
	int pilot = PartyUp_Index( values[ 5 ] )
	int titan = PartyUp_Index( values[ 6 ] )
	if ( IsValidPilotLoadoutIndex( pilot ) )
		SetPersistentSpawnLoadoutIndex( player, "pilot", pilot )
	if ( IsValidTitanLoadoutIndex( titan ) )
		SetPersistentSpawnLoadoutIndex( player, "titan", titan )
	player.SetPersistentVar( PARTY_LOADOUTS_IN, true )
	thread UpdateCachedLoadouts()
	printt( "[Party]", player.GetPlayerName(), "has their own loadouts here." + ( refused > 0 ? " " + refused + " values don't exist in this match." : "" ) )
	return true
}

// They were in the match already: what they carry changes now if they only just spawned, or else the
// next time they do. The same as after the loadout menu.
void function PartyUp_WearLoadouts( entity player )
{
	player.s.loadoutDirty <- true
	EarnMeterMP_SetTitanLoadout( player )
}

// ---------------------------------------------------------------- the older way, with commands

// PartyUp_Loadouts <kind> <index> <property> <value> | <kind> <index> <property> <value> | ...
// Several values per command (1.6.1+), so a member's whole loadout fits in a few commands and the
// server's limit on commands per second isn't hit.
bool function PartyUp_CC_Loadouts( entity player, array<string> args )
{
	if ( !PartyUp_RelayHosting() || !IsValid( player ) )
		return true
	bool changed = false
	array<string> one = []
	foreach ( arg in args )
	{
		if ( arg == "|" )
		{
			changed = PartyUp_LoadoutsOne( player, one ) || changed
			one = []
		}
		else
		{
			one.append( arg )
		}
	}
	changed = PartyUp_LoadoutsOne( player, one ) || changed
	if ( changed )
		thread UpdateCachedLoadouts() // once for all of them
	return true
}

bool function PartyUp_LoadoutsOne( entity player, array<string> one )
{
	if ( one.len() < 4 )
		return false
	return PartyUp_SetLoadout( player, one[ 0 ], PartyUp_Index( one[ 1 ] ), one[ 2 ], PartyUp_UnescapeValue( one[ 3 ] ) )
}

// PartyUp_Loadout <pilot|titan> <index> <property> <value...>
bool function PartyUp_CC_Loadout( entity player, array<string> args )
{
	if ( !PartyUp_RelayHosting() || !IsValid( player ) || args.len() < 4 )
		return true
	string value = args[ 3 ]
	for ( int i = 4; i < args.len(); i++ ) // names can have spaces
		value += " " + args[ i ]
	if ( PartyUp_SetLoadout( player, args[ 0 ], PartyUp_Index( args[ 1 ] ), args[ 2 ], value ) )
		thread UpdateCachedLoadouts()
	return true
}

// ---------------------------------------------------------------- one value

// Whether it could be set. False: there's no such loadout, property or item here.
bool function PartyUp_SetLoadout( entity player, string kind, int index, string prop, string text )
{
	string value = strip( text )
	if ( value == "none" )
		value = ""

	var propEnum = null
	if ( kind == "pilot" )
	{
		if ( !IsValidPilotLoadoutIndex( index ) || !IsValidPilotLoadoutProperty( prop ) )
			return false
		propEnum = GetPilotLoadoutPropertyEnum( prop )
	}
	else if ( kind == "titan" )
	{
		if ( !IsValidTitanLoadoutIndex( index ) || !IsValidTitanLoadoutProperty( prop ) )
			return false
		propEnum = GetTitanLoadoutPropertyEnum( prop )
	}
	else
	{
		return false
	}

	// Named items must exist here (another mod's weapon the host doesn't run is refused). A number has
	// to be one, or reading it would stop the match with a script error.
	if ( propEnum != null && !PersistenceEnumValueIsValid( propEnum, value ) )
		return false
	if ( GetPersistentLoadoutPropertyType( prop ) == "int" && PartyUp_Index( value ) < 0 )
		return false
	if ( prop == "name" )
		value = PartyUp_ShortName( value )

	SetPlayerPersistentVarWithoutValidation( player, kind, index, prop, value )

	// Same follow-up the game does after a loadout change: clear children that don't fit a
	// new parent, and refresh the player's cached loadouts. It insists on there being a parent.
	if ( value != "" )
		ResolveInvalidLoadoutChildValues( player, kind, index, prop, value )
	if ( kind == "pilot" )
		player.p.pilotLoadoutChanged = true
	else
		player.p.titanLoadoutChanged = true
	return true
}

// Never ends in the middle of a letter that takes several bytes.
string function PartyUp_ShortName( string name )
{
	if ( name.len() <= NAME_MOST )
		return name
	int end = NAME_MOST
	while ( end > 0 )
	{
		var c = name[ end ]
		if ( ( expect int( c ) & 0xC0 ) != 0x80 )
			break
		end--
	}
	return name.slice( 0, end )
}
