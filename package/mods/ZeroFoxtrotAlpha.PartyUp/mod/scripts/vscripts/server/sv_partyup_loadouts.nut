untyped
// PartyUp (host side): let party members use their own loadouts in a private match hosted
// through the Steam relay, including gear the host's server would treat as locked.
//
// Relay members join without Northstar's sign-in, so this server holds placeholder data for
// them (level 1). With progression on, the game's own SetPersistentLoadoutValue refuses
// anything unlocked above that. PartyUp_Loadout sets the same fields but skips only the
// "is it unlocked" check: the loadout type, slot and property must be real, and a weapon,
// mod, ability or other named item must exist on this server, so a bad value can't break
// the match.
//
// Only active while PartyUp hosts through the relay (insecure sign-in allowed and not listed
// in the server browser), where everyone who can connect is in the host's Steam party.

global function PartyUp_ServerInit

void function PartyUp_ServerInit()
{
	AddClientCommandCallback( "PartyUp_Loadout", PartyUp_CC_Loadout )
	AddClientCommandCallback( "PartyUp_Loadouts", PartyUp_CC_Loadouts )
}

// PartyUp_Loadouts <kind> <index> <property> <value...> | <kind> <index> <property> <value...> | ...
// Several values per command (1.6.1+), so a member's whole loadout fits in a few commands and
// the server's limit on commands per second isn't hit.
// Each value arrives as one piece with spaces and the like as %XX (see PartyUp_EscapeValue).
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

// A loadout's number, or -1 (no such loadout) if it isn't one: tointeger() errors on bad input.
int function PartyUp_Index( string text )
{
	if ( text.len() == 0 || text.len() > 3 )
		return -1
	for ( int i = 0; i < text.len(); i++ )
	{
		var c = text[ i ]
		if ( c < '0' || c > '9' )
			return -1
	}
	return text.tointeger()
}

string function PartyUp_UnescapeValue( string value )
{
	if ( value.find( "%" ) == null )
		return value
	string hex = "0123456789ABCDEF"
	string out = ""
	int i = 0
	while ( i < value.len() )
	{
		string c = value.slice( i, i + 1 )
		if ( c == "%" && i + 3 <= value.len() )
		{
			var hi = hex.find( value.slice( i + 1, i + 2 ).toupper() )
			var lo = hex.find( value.slice( i + 2, i + 3 ).toupper() )
			if ( hi != null && lo != null )
			{
				out += format( "%c", expect int( hi ) * 16 + expect int( lo ) )
				i += 3
				continue
			}
		}
		out += c
		i++
	}
	return out
}

bool function PartyUp_RelayHosting()
{
	return GetConVarBool( "ns_auth_allow_insecure" ) && !GetConVarBool( "ns_report_server_to_masterserver" )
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

// Returns whether it was set.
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

	// Named items must exist here (another mod's weapon the host doesn't run is refused).
	if ( propEnum != null && !PersistenceEnumValueIsValid( propEnum, value ) )
		return false

	SetPlayerPersistentVarWithoutValidation( player, kind, index, prop, value )

	// Same follow-up the game does after a loadout change: clear children that don't fit a
	// new parent, and refresh the player's cached loadouts.
	ResolveInvalidLoadoutChildValues( player, kind, index, prop, value )
	if ( kind == "pilot" )
		player.p.pilotLoadoutChanged = true
	else
		player.p.titanLoadoutChanged = true
	return true
}
