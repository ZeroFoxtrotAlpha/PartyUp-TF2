untyped
// Split screen: shows the loadouts of somebody else on this screen in the game's own loadout pages. The
// menus and the 3D picture next to them each have their own copy of what's in your loadouts, so this
// runs in both. Your real ones, in the match's data, aren't touched.

global function PartyUp_ShowLoadouts
#if UI
global function PartyUp_ShownInUse
#endif

// `player`: 2 to 4, or 1 for your own again. False: there's nothing to show yet.
bool function PartyUp_ShowLoadouts( int player )
{
	if ( player < 2 )
	{
		UpdateAllCachedPilotLoadouts()
		UpdateAllCachedTitanLoadouts()
		return true
	}
	array<string> values = PartyUp_CouchValues( player )
	if ( values.len() == 0 )
		return false
	int at = PARTY_LOADOUTS_HEAD
	array<string> pilotProps = PartyUp_PilotProps()
	for ( int i = 0; i < NUM_PERSISTENT_PILOT_LOADOUTS; i++ )
	{
		PilotLoadoutDef loadout = GetCachedPilotLoadout( i )
		foreach ( string prop in pilotProps )
		{
			SetPilotLoadoutValue( loadout, prop, PartyUp_ShownValue( prop, values[ at ] ) )
			at++
		}
		UpdateDerivedPilotLoadoutData( loadout )
	}
	array<string> titanProps = PartyUp_TitanProps()
	for ( int i = 0; i < NUM_PERSISTENT_TITAN_LOADOUTS; i++ )
	{
		TitanLoadoutDef loadout = GetCachedTitanLoadout( i )
		foreach ( string prop in titanProps )
		{
			SetTitanLoadoutValue( loadout, prop, PartyUp_ShownValue( prop, values[ at ] ) )
			at++
		}
		UpdateDerivedTitanLoadoutData( loadout )
		OverwriteLoadoutWithDefaultsForSetFile( loadout )
	}
	return true
}

string function PartyUp_ShownValue( string prop, string text )
{
	string value = PartyUp_UnescapeValue( text )
	if ( GetPersistentLoadoutPropertyType( prop ) == "int" )
		return string( maxint( PartyUp_Index( value ), 0 ) )
	return value == "none" ? "" : value
}

// Empty if their copy has none yet, or has them in another shape.
array<string> function PartyUp_CouchValues( int player )
{
	table said = PU_Split( "said " + player )
	string text = "loadouts" in said ? expect string( said.loadouts ) : ""
	array<string> values = split( text, " " )
	int most = PARTY_LOADOUTS_HEAD + NUM_PERSISTENT_PILOT_LOADOUTS * PartyUp_PilotProps().len() + NUM_PERSISTENT_TITAN_LOADOUTS * PartyUp_TitanProps().len()
	if ( text.find( PartyUp_LoadoutsHead() ) != 0 || values.len() != most )
		return []
	return values
}

#if UI
// Which Pilot and which Titan they play with.
int[2] function PartyUp_ShownInUse( int player )
{
	int[2] used
	array<string> values = PartyUp_CouchValues( player )
	if ( values.len() == 0 )
		return used
	int pilot = PartyUp_Index( values[ 5 ] )
	int titan = PartyUp_Index( values[ 6 ] )
	used[ 0 ] = IsValidPilotLoadoutIndex( pilot ) ? pilot : 0
	used[ 1 ] = IsValidTitanLoadoutIndex( titan ) ? titan : 0
	return used
}
#endif
