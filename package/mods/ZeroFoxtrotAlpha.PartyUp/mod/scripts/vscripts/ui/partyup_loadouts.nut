untyped
// PartyUp: keep your own loadouts in private matches hosted through the Steam relay.
//
// Relay members join without Northstar's master-server sign-in, so the host's server gives them
// placeholder player data (default loadouts). While you're in your own lobby or a normal
// server, this remembers your pilot and titan loadouts; after you join a relay match it sends
// them to the host's server with the game's own loadout command (SetPersistentLoadoutValue,
// the same one the loadout menus use). It runs again after every map change, because the host
// doesn't keep relay members' data between maps.

global function PartyUp_LoadoutsThink
global function PartyUp_LoadoutsRelayJoined

const float SNAPSHOT_INTERVAL = 10.0
const float APPLY_SETTLE = 2.0       // after a map loads, give persistence a moment
const int SEND_PER_BATCH = 8
const float SEND_GAP = 0.1

// Pilot and titan loadout properties in the order the server expects: a parent (weapon, titan)
// before its children (mods, skins), so a parent change doesn't reset what we sent before it.
array<string> function PartyUp_PilotProps()
{
	array<string> props = [
		"name", "suit", "race", "execution",
		"primary", "primaryAttachment", "primaryMod1", "primaryMod2", "primaryMod3",
		"secondary", "secondaryMod1", "secondaryMod2", "secondaryMod3",
		"weapon3", "weapon3Mod1", "weapon3Mod2", "weapon3Mod3",
		"ordnance", "passive1", "passive2",
		"skinIndex", "camoIndex",
		"primarySkinIndex", "primaryCamoIndex",
		"secondarySkinIndex", "secondaryCamoIndex",
		"weapon3SkinIndex", "weapon3CamoIndex"
	]
	return props
}

array<string> function PartyUp_TitanProps()
{
	array<string> props = [
		"name", "titanClass", "isPrime", "primaryMod", "special", "antirodeo",
		"passive1", "passive2", "passive3", "passive4", "passive5", "passive6",
		"skinIndex", "camoIndex", "decalIndex",
		"primarySkinIndex", "primaryCamoIndex",
		"primeSkinIndex", "primeCamoIndex", "primeDecalIndex",
		"titanExecution", "showArmBadge"
	]
	return props
}

struct
{
	// "pilot 0 primary" -> "mp_weapon_r97" (values exactly as SetPersistentLoadoutValue takes them)
	table<string, string> snapshot = {}
	int pilotSpawn = -1
	int titanSpawn = -1
	float snapshotAt = -99.0

	bool relayJoined = false
	string appliedLevel = ""
	bool applying = false
} file

// The member's relay join started (from FollowTo).
void function PartyUp_LoadoutsRelayJoined()
{
	file.relayJoined = true
	file.appliedLevel = ""
}

void function PartyUp_LoadoutsThink( table st )
{
	// The leader stopped hosting through the relay (or we left the party): whatever we're on
	// now isn't a relay match.
	if ( file.relayJoined && !( "hostKind" in st && st.hostKind == "relay" && "inParty" in st && st.inParty ) )
	{
		file.relayJoined = false
		file.appliedLevel = ""
		file.snapshotAt = -99.0
	}

	if ( !file.relayJoined )
	{
		// Our own data: remember it now and then.
		if ( Time() - file.snapshotAt >= SNAPSHOT_INTERVAL )
		{
			file.snapshotAt = Time()
			PartyUp_LoadoutsSnapshot()
		}
		return
	}

	// Back in our own lobby: the relay match is over, our own data is back.
	if ( IsConnected() && IsLobby() && !GetMenuVarBool( "isPrivateMatch" ) )
	{
		file.relayJoined = false
		file.appliedLevel = ""
		file.snapshotAt = -99.0
		return
	}

	if ( file.applying || !IsConnected() || !IsFullyConnected() )
		return
	string level = string( uiGlobal.loadedLevel )
	if ( level == "" || level == file.appliedLevel )
		return
	if ( file.snapshot.len() == 0 )
	{
		file.appliedLevel = level
		PU_LoadoutNotice( "Couldn't bring your loadouts into this match: PartyUp hadn't seen them yet. Open your own lobby once before joining." )
		return
	}
	thread PartyUp_LoadoutsApply( level )
}

bool function PartyUp_PersistenceReady()
{
	if ( !IsConnected() || GetUIPlayer() == null )
		return false
	return IsPersistenceAvailable()
}

string function PartyUp_LoadoutValue( entity player, string kind, int index, string prop )
{
	var value = player.GetPersistentVar( kind + "Loadouts[" + index + "]." + prop )
	if ( value == null )
		return "none"
	if ( type( value ) == "bool" )
		return value ? "1" : "0"
	string s = string( value )
	// Client commands split on spaces and quotes: keep names to plain text (spaces are rejoined
	// by the server's handler).
	s = PU_Replace( PU_Replace( s, "\"", "'" ), ";", "," )
	return s == "" ? "none" : s
}

void function PartyUp_LoadoutsSnapshot()
{
	if ( !PartyUp_PersistenceReady() )
		return
	entity player = GetUIPlayer()
	table<string, string> snap = {}
	try
	{
		for ( int i = 0; i < NUM_PERSISTENT_PILOT_LOADOUTS; i++ )
			foreach ( prop in PartyUp_PilotProps() )
				snap[ "pilot " + i + " " + prop ] <- PartyUp_LoadoutValue( player, "pilot", i, prop )
		for ( int i = 0; i < NUM_PERSISTENT_TITAN_LOADOUTS; i++ )
			foreach ( prop in PartyUp_TitanProps() )
				snap[ "titan " + i + " " + prop ] <- PartyUp_LoadoutValue( player, "titan", i, prop )
		file.pilotSpawn = player.GetPersistentVarAsInt( "pilotSpawnLoadout.index" )
		file.titanSpawn = player.GetPersistentVarAsInt( "titanSpawnLoadout.index" )
	}
	catch ( ex )
	{
		printt( "[PartyUp] Couldn't read your loadouts: " + ex )
		return
	}
	file.snapshot = snap
}

void function PartyUp_LoadoutsApply( string level )
{
	file.applying = true
	OnThreadEnd( function() : ()
	{
		file.applying = false
	} )

	// Wait for the host's data for us to arrive.
	float until = Time() + 20.0
	while ( Time() < until && !PartyUp_PersistenceReady() )
		wait 0.5
	if ( !PartyUp_PersistenceReady() || string( uiGlobal.loadedLevel ) != level )
		return
	wait APPLY_SETTLE
	if ( !PartyUp_PersistenceReady() || string( uiGlobal.loadedLevel ) != level )
		return

	// Turn progression off for us on this server, so our gear isn't locked behind the
	// placeholder data's level 1.
	ClientCommand( "ns_progression 0" )
	wait SEND_GAP

	// Send every property of each loadout that differs (all of it, in order, so parent changes
	// can't reset children we skipped).
	entity player = GetUIPlayer()
	array<string> commands = []
	PartyUp_LoadoutsDiff( player, "pilot", NUM_PERSISTENT_PILOT_LOADOUTS, PartyUp_PilotProps(), commands )
	PartyUp_LoadoutsDiff( player, "titan", NUM_PERSISTENT_TITAN_LOADOUTS, PartyUp_TitanProps(), commands )

	int sent = 0
	foreach ( command in commands )
	{
		if ( !IsConnected() || string( uiGlobal.loadedLevel ) != level )
			return
		ClientCommand( command )
		sent++
		if ( sent % SEND_PER_BATCH == 0 )
			wait SEND_GAP
	}
	if ( file.pilotSpawn >= 0 )
		ClientCommand( "RequestPilotLoadout " + file.pilotSpawn )
	if ( file.titanSpawn >= 0 )
		ClientCommand( "RequestTitanLoadout " + file.titanSpawn )

	file.appliedLevel = level
	if ( commands.len() > 0 )
		PU_LoadoutNotice( "Your loadouts are back for this match (sent through the Steam relay)." )
}

void function PartyUp_LoadoutsDiff( entity player, string kind, int count, array<string> props, array<string> commands )
{
	for ( int i = 0; i < count; i++ )
	{
		bool differs = false
		foreach ( prop in props )
		{
			string key = kind + " " + i + " " + prop
			if ( !( key in file.snapshot ) )
				continue
			string now = "none"
			try
			{
				now = PartyUp_LoadoutValue( player, kind, i, prop )
			}
			catch ( ex )
			{
				now = "?"
			}
			if ( now != file.snapshot[ key ] )
			{
				differs = true
				break
			}
		}
		if ( !differs )
			continue
		foreach ( prop in props )
		{
			string key = kind + " " + i + " " + prop
			if ( key in file.snapshot )
				commands.append( "SetPersistentLoadoutValue " + key + " " + file.snapshot[ key ] )
		}
	}
}

void function PU_LoadoutNotice( string text )
{
	PartyUp_Notice( text )
}

string function PU_Replace( string s, string from, string to )
{
	string out = ""
	int start = 0
	for ( ;; )
	{
		var at = s.find( from, start )
		if ( at == null )
			break
		int idx = expect int( at )
		out += s.slice( start, idx ) + to
		start = idx + from.len()
	}
	return out + s.slice( start )
}
