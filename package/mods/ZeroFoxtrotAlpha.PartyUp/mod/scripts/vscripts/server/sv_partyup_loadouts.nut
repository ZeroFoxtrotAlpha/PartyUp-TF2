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

	string kind = args[ 0 ]
	if ( kind != "pilot" && kind != "titan" )
		return true

	int index = args[ 1 ].tointeger()
	string prop = args[ 2 ]
	string value = args[ 3 ]
	for ( int i = 4; i < args.len(); i++ ) // names can have spaces
		value += " " + args[ i ]
	value = strip( value )
	if ( value == "none" )
		value = ""

	var propEnum = null
	if ( kind == "pilot" )
	{
		if ( !IsValidPilotLoadoutIndex( index ) || !IsValidPilotLoadoutProperty( prop ) )
			return true
		propEnum = GetPilotLoadoutPropertyEnum( prop )
	}
	else
	{
		if ( !IsValidTitanLoadoutIndex( index ) || !IsValidTitanLoadoutProperty( prop ) )
			return true
		propEnum = GetTitanLoadoutPropertyEnum( prop )
	}

	// Named items must exist here (another mod's weapon the host doesn't run is refused).
	if ( propEnum != null && !PersistenceEnumValueIsValid( propEnum, value ) )
		return true

	SetPlayerPersistentVarWithoutValidation( player, kind, index, prop, value )

	// Same follow-up the game does after a loadout change: clear children that don't fit a
	// new parent, and refresh the player's cached loadouts.
	ResolveInvalidLoadoutChildValues( player, kind, index, prop, value )
	if ( kind == "pilot" )
		player.p.pilotLoadoutChanged = true
	else
		player.p.titanLoadoutChanged = true
	thread UpdateCachedLoadouts()

	return true
}
