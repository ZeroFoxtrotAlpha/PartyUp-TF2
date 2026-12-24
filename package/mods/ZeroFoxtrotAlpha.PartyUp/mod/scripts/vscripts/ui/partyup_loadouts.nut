untyped
// PartyUp: keep your own loadouts in private matches hosted through the Steam relay.
//
// Relay members join without Northstar's master-server sign-in, so the host's server gives them
// placeholder player data (default loadouts). While you're in your own lobby or a normal
// server, this remembers your pilot and titan loadouts; after you join a relay match it sends
// them to the host's server with the game's own loadout command (SetPersistentLoadoutValue,
// the same one the loadout menus use). It runs again after every map change, because the host
// doesn't keep relay members' data between maps.
//
// It sends through the host's PartyUp first (PartyUp_Loadout, server/sv_partyup_loadouts.nut),
// which skips only the "is it unlocked" check, so gear above the placeholder data's level 1
// works with progression on. Anything that didn't stick is retried with the game's own
// SetPersistentLoadoutValue (for a host on an older PartyUp), and the rest is reported.

global function PartyUp_LoadoutsThink
global function PartyUp_LoadoutsRelayJoined
global function PartyUp_LoadoutsLeftRelay

const float SNAPSHOT_INTERVAL = 10.0
const float APPLY_SETTLE = 2.0       // after a map loads, give persistence a moment
// Servers kick a client that sends too many console commands a second ("Sent too many stringcmd
// commands"), and the game sends its own on join too. So values go several to a command, one
// command at a time with a gap: about 6 commands a second.
const float SEND_GAP = 0.15
const int PACK_MAX_CHARS = 200       // one packed command stays well under the command length limit
// The game splits a command into at most 64 pieces and drops the rest, so a packed command
// holds at most this many values (5 pieces each: kind, index, property, value, "|").
const int PACK_MAX_VALUES = 11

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
	// After we've sent our loadouts on this map: what the host had for each field, so changes
	// the player makes during the match are kept for the next map.
	table<string, string> afterApply = {}
	float watchAt = -99.0
	// The relay match's server name (read once we're in it), to notice when we're on some other
	// server. And whether the relay connect has actually taken us off the server we were on.
	string relayServer = ""
	bool sawReconnect = false
	float relayJoinedAt = -99.0
	string serverAtJoin = ""
	int pilotSpawnAtApply = -1
	int titanSpawnAtApply = -1

	// Loadout edits made during a relay match. The host's server only has a stand-in copy of
	// our data, so they're written to our own loadouts when we're back in our own lobby.
	table<string, string> pending = {}
	int pendingPilotSpawn = -1
	int pendingTitanSpawn = -1
	bool writingBack = false
} file

// The member's relay join started (from FollowTo).
void function PartyUp_LoadoutsRelayJoined( string serverName = "" )
{
	file.relayJoined = true
	file.appliedLevel = ""
	file.relayServer = ""
	file.sawReconnect = false
	file.relayJoinedAt = Time()
	file.serverAtJoin = PartyUp_CurrentServer() // "" in our own lobby
}

// We're joining a normal (master-server) server: whatever comes next isn't a relay match, so
// our loadouts must not be pushed there. Edits from the relay match stay pending.
void function PartyUp_LoadoutsLeftRelay()
{
	file.relayJoined = false
	file.appliedLevel = ""
	file.afterApply = {}
	file.relayServer = ""
	file.sawReconnect = false
	file.snapshotAt = -99.0
}

void function PartyUp_LoadoutsThink( table st )
{
	// The leader stopped hosting through the relay (or we left the party): whatever we're on
	// now isn't a relay match.
	if ( file.relayJoined && !( "hostKind" in st && st.hostKind == "relay" && "inParty" in st && st.inParty ) )
		PartyUp_LoadoutsLeftRelay()
	// The leader's server is in the server list: a public server, not the relay match.
	if ( file.relayJoined && "serverId" in st && st.serverId != "" )
		PartyUp_LoadoutsLeftRelay()
	// We're on a different server than the relay match (joined one from the server browser).
	if ( file.relayJoined && file.relayServer != "" && IsConnected() && IsFullyConnected() )
	{
		string here = PartyUp_CurrentServer()
		if ( here != "" && here != file.relayServer )
			PartyUp_LoadoutsLeftRelay()
	}

	// Until the relay connect has taken us off the server we were on, we're still on that one:
	// never apply there. If it never happens (the join failed), forget the relay join.
	if ( file.relayJoined && !file.sawReconnect )
	{
		// Off the old server: disconnected, loading, or already on another one (the UI may not
		// get a moment during a fast load, so a different server name counts too).
		if ( !IsConnected() || !IsFullyConnected() || PartyUp_CurrentServer() != file.serverAtJoin )
			file.sawReconnect = true
		else if ( Time() - file.relayJoinedAt > 30.0 )
			PartyUp_LoadoutsLeftRelay()
	}

	if ( !file.relayJoined )
	{
		// Back in our own lobby with edits from a relay match: save them to our own loadouts.
		if ( ( file.pending.len() > 0 || file.pendingPilotSpawn >= 0 || file.pendingTitanSpawn >= 0 ) && !file.writingBack
			&& IsConnected() && IsFullyConnected() && IsLobby() && !GetMenuVarBool( "isPrivateMatch" ) )
		{
			thread PartyUp_LoadoutsWriteBack()
			return
		}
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
		PartyUp_LoadoutsLeftRelay()
		return
	}

	if ( file.applying || !file.sawReconnect || !IsConnected() || !IsFullyConnected() )
		return
	string level = uiGlobal.loadedLevel
	if ( level == "" )
		return
	if ( level == file.appliedLevel )
	{
		// Loadouts are in: keep any the player edits during the match.
		if ( Time() - file.watchAt >= SNAPSHOT_INTERVAL )
		{
			file.watchAt = Time()
			PartyUp_LoadoutsWatch()
		}
		return
	}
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
	PartyUp_LoadoutsRead( player, snap )
	if ( snap.len() == 0 )
		return
	try
	{
		file.pilotSpawn = player.GetPersistentVarAsInt( "pilotSpawnLoadout.index" )
		file.titanSpawn = player.GetPersistentVarAsInt( "titanSpawnLoadout.index" )
	}
	catch ( ex )
	{
		printt( "[PartyUp] Couldn't read your loadouts: " + ex )
		return
	}
	// Edits from a relay match that aren't saved yet win over what's stored, so the next relay
	// match brings them too.
	foreach ( key, value in file.pending )
		snap[ key ] <- value
	if ( file.pendingPilotSpawn >= 0 )
		file.pilotSpawn = file.pendingPilotSpawn
	if ( file.pendingTitanSpawn >= 0 )
		file.titanSpawn = file.pendingTitanSpawn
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
	if ( !PartyUp_PersistenceReady() || uiGlobal.loadedLevel != level )
		return
	wait APPLY_SETTLE
	if ( !PartyUp_PersistenceReady() || uiGlobal.loadedLevel != level )
		return
	// Only ever into the relay match: never push loadouts onto a public server, where they'd
	// overwrite the player's real ones.
	if ( !file.relayJoined || !file.sawReconnect )
		return
	string here = PartyUp_CurrentServer()
	if ( file.relayServer == "" )
		file.relayServer = here
	else if ( here != "" && here != file.relayServer )
		return

	// Progression stays as the player set it (Northstar sends that preference on connect).

	// 1. Through the host's PartyUp (1.5.0-labs.3+): sets our fields without the "is it unlocked"
	//    check, so gear above the placeholder data's level 1 works with progression on.
	entity player = GetUIPlayer()
	array<string> commands = []
	PartyUp_LoadoutsDiff( player, "pilot", NUM_PERSISTENT_PILOT_LOADOUTS, PartyUp_PilotProps(), commands )
	PartyUp_LoadoutsDiff( player, "titan", NUM_PERSISTENT_TITAN_LOADOUTS, PartyUp_TitanProps(), commands )
	if ( commands.len() == 0 )
	{
		table<string, string> same = {}
		PartyUp_LoadoutsDone( level, same )
		if ( IsLobby() )
			PU_LoadoutNotice( "Your loadouts are ready for this match." )
		return
	}
	// 1.6.1+ hosts: several values per command (PartyUp_Loadouts).
	// Progress in party chat while waiting in the private lobby (in a match it's quiet).
	if ( IsLobby() )
		PU_LoadoutNotice( "Sending your loadouts to the host (" + commands.len() + " settings)..." )
	if ( !PartyUp_LoadoutsSendPacked( commands, level ) )
		return

	// 2. Anything still different: a 1.6.0 host only knows the one-value command, and a host
	//    without PartyUp only the game's own (which refuses gear above level 1 with progression on).
	array<string> retry = PartyUp_LoadoutsStillDifferent( commands, level, 2.0 )
	if ( retry.len() > 0 && !PartyUp_LoadoutsSend( "PartyUp_Loadout ", retry, level ) )
		return
	if ( retry.len() > 0 )
		retry = PartyUp_LoadoutsStillDifferent( retry, level, 2.0 )
	if ( retry.len() > 0 && !PartyUp_LoadoutsSend( "SetPersistentLoadoutValue ", retry, level ) )
		return
	if ( !PartyUp_PersistenceReady() || uiGlobal.loadedLevel != level )
		return

	if ( file.pilotSpawn >= 0 )
		ClientCommand( "RequestPilotLoadout " + file.pilotSpawn )
	if ( file.titanSpawn >= 0 )
		ClientCommand( "RequestTitanLoadout " + file.titanSpawn )

	// The game's menus keep a copy of your loadouts from when the map loaded and nothing
	// refreshes it when the server changes them, so the private lobby would still show the
	// defaults. Ask for a refresh (Northstar's own call after a loadout edit; client and UI
	// both), in its own thread so a problem there can't stop the "ready" notice.
	thread PartyUp_RefreshLoadoutMenus()

	wait ( retry.len() > 0 ? 2.0 : 0.5 )
	if ( !PartyUp_PersistenceReady() || uiGlobal.loadedLevel != level )
		return
	array<string> refused = []
	table<string, string> after = {}
	PartyUp_LoadoutsRead( GetUIPlayer(), after )
	foreach ( key in commands )
	{
		if ( key in after && after[ key ] != file.snapshot[ key ] && !PartyUp_IsCosmeticKey( key ) )
			refused.append( key )
	}
	PartyUp_LoadoutsDone( level, after )

	if ( refused.len() == 0 )
	{
		PU_LoadoutNotice( "Your loadouts are ready for this match. Your loadout menus update in a moment." )
		return
	}
	array<string> shown = []
	foreach ( key in refused )
	{
		if ( shown.len() == 3 )
			break
		shown.append( PartyUp_DescribeKey( key, file.snapshot[ key ] ) )
	}
	string more = refused.len() > shown.len() ? " and " + ( refused.len() - shown.len() ) + " more" : ""
	string why = retry.len() == refused.len() && GetConVarBool( "ns_progression_enabled" )
		? "The host may be on an older PartyUp: with progression on, its server sees you at level 1. Ask them to update, or turn progression off."
		: "The host's server doesn't have them (another mod's items?)."
	PU_LoadoutNotice( "Loadouts are back, but " + refused.len() + " item(s) couldn't be used here: " + PartyUp_JoinList( shown ) + more + ". " + why )
}

// The keys whose value on the host still isn't ours, after waiting `delay` for the server.
array<string> function PartyUp_LoadoutsStillDifferent( array<string> keys, string level, float delay )
{
	array<string> out = []
	wait delay
	if ( !PartyUp_PersistenceReady() || uiGlobal.loadedLevel != level )
		return out
	table<string, string> now = {}
	PartyUp_LoadoutsRead( GetUIPlayer(), now )
	foreach ( key in keys )
	{
		if ( key in now && now[ key ] != file.snapshot[ key ] )
			out.append( key )
	}
	return out
}

// Sends "<prefix><key> <value>" for each key, one command per SEND_GAP. False if the match went away.
bool function PartyUp_LoadoutsSend( string prefix, array<string> keys, string level )
{
	foreach ( key in keys )
	{
		if ( !IsConnected() || uiGlobal.loadedLevel != level )
			return false
		ClientCommand( prefix + key + " " + file.snapshot[ key ] )
		wait SEND_GAP
	}
	return true
}

// Sends "PartyUp_Loadouts <key> <value> | <key> <value> | ..." with as many values per command as
// fit in PACK_MAX_CHARS, one command per SEND_GAP. False if the match went away.
bool function PartyUp_LoadoutsSendPacked( array<string> keys, string level )
{
	string pack = ""
	int count = 0
	int shownPercent = 0 // progress in party chat at 25%, 50% and 75%
	for ( int i = 0; i <= keys.len(); i++ )
	{
		string entry = ""
		if ( i < keys.len() )
			entry = keys[ i ] + " " + PartyUp_EscapeValue( file.snapshot[ keys[ i ] ] )
		if ( pack != "" && ( i == keys.len() || count >= PACK_MAX_VALUES || pack.len() + entry.len() + 3 > PACK_MAX_CHARS ) )
		{
			if ( !IsConnected() || uiGlobal.loadedLevel != level )
				return false
			ClientCommand( "PartyUp_Loadouts " + pack )
			pack = ""
			count = 0
			int percent = keys.len() > 0 ? ( i * 100 ) / keys.len() : 100
			if ( IsLobby() && keys.len() >= 30 && i < keys.len() && percent / 25 > shownPercent / 25 && percent < 100 )
			{
				shownPercent = ( percent / 25 ) * 25
				PU_LoadoutNotice( "Loadouts: " + shownPercent + "% sent..." )
			}
			wait SEND_GAP
		}
		if ( entry != "" )
		{
			pack = pack == "" ? entry : pack + " | " + entry
			count++
		}
	}
	return true
}

// One value as one piece of a command: the game splits commands at spaces and at ( ) ' : { },
// so those (and % and |) become %XX, which the host's PartyUp decodes.
string function PartyUp_EscapeValue( string value )
{
	string out = ""
	for ( int i = 0; i < value.len(); i++ )
	{
		string c = value.slice( i, i + 1 )
		switch ( c )
		{
			case "%": out += "%25"; break
			case " ": out += "%20"; break
			case "(": out += "%28"; break
			case ")": out += "%29"; break
			case "'": out += "%27"; break
			case ":": out += "%3A"; break
			case "{": out += "%7B"; break
			case "}": out += "%7D"; break
			case "|": out += "%7C"; break
			default: out += c
		}
	}
	return out
}

void function PartyUp_RefreshLoadoutMenus()
{
	try
	{
		UpdateCachedLoadouts_Delayed()
	}
	catch ( err )
	{
		printt( "[PartyUp] Couldn't refresh the loadout menus: " + err )
	}
}

// Loadouts are in for this map: remember what the host has, to spot in-match edits.
void function PartyUp_LoadoutsDone( string level, table<string, string> after )
{
	if ( after.len() == 0 && PartyUp_PersistenceReady() )
		PartyUp_LoadoutsRead( GetUIPlayer(), after )
	file.afterApply = after
	file.watchAt = Time()
	file.appliedLevel = level
	try
	{
		file.pilotSpawnAtApply = GetUIPlayer().GetPersistentVarAsInt( "pilotSpawnLoadout.index" )
		file.titanSpawnAtApply = GetUIPlayer().GetPersistentVarAsInt( "titanSpawnLoadout.index" )
	}
	catch ( ex )
	{
		file.pilotSpawnAtApply = -1
		file.titanSpawnAtApply = -1
	}
}

// Fields the server may change on its own when it fixes skin/camo pairs: not worth reporting.
bool function PartyUp_IsCosmeticKey( string key )
{
	return key.find( "SkinIndex" ) != null || key.find( "CamoIndex" ) != null || key.find( "skinIndex" ) != null
		|| key.find( "camoIndex" ) != null || key.find( "decalIndex" ) != null || key.find( "DecalIndex" ) != null
}

// "pilot 2 primary" + "mp_weapon_r97" -> "pilot loadout 3 primary (mp_weapon_r97)"
string function PartyUp_DescribeKey( string key, string value )
{
	array<string> parts = split( key, " " )
	if ( parts.len() < 3 )
		return key
	return parts[ 0 ] + " loadout " + ( parts[ 1 ].tointeger() + 1 ) + " " + parts[ 2 ] + " (" + value + ")"
}

string function PartyUp_JoinList( array<string> items )
{
	string out = ""
	foreach ( i, item in items )
		out += ( i > 0 ? ", " : "" ) + item
	return out
}

// During a relay match: fields the player changed since we applied go into the snapshot, so
// the next map keeps the edit instead of putting the old loadout back.
void function PartyUp_LoadoutsWatch()
{
	if ( !PartyUp_PersistenceReady() || file.afterApply.len() == 0 )
		return
	table<string, string> now = {}
	PartyUp_LoadoutsRead( GetUIPlayer(), now )
	foreach ( key, value in now )
	{
		if ( key in file.afterApply && file.afterApply[ key ] != value )
		{
			if ( key in file.snapshot )
				file.snapshot[ key ] = value
			else
				file.snapshot[ key ] <- value
			file.afterApply[ key ] = value
			if ( key in file.pending )
				file.pending[ key ] = value
			else
				file.pending[ key ] <- value
		}
	}
	try
	{
		int pilot = GetUIPlayer().GetPersistentVarAsInt( "pilotSpawnLoadout.index" )
		int titan = GetUIPlayer().GetPersistentVarAsInt( "titanSpawnLoadout.index" )
		file.pilotSpawn = pilot
		file.titanSpawn = titan
		if ( file.pilotSpawnAtApply >= 0 && pilot != file.pilotSpawnAtApply )
			file.pendingPilotSpawn = pilot
		if ( file.titanSpawnAtApply >= 0 && titan != file.titanSpawnAtApply )
			file.pendingTitanSpawn = titan
	}
	catch ( ex )
	{
	}
}

// In our own lobby after a relay match: write the loadout edits made there to our own
// loadouts, with the game's own command (our lobby is our own server, so it saves them like an
// edit in the loadout menu). Parents go before their children, as when sending to the host.
// Anything the game refuses here (gear we haven't unlocked ourselves) is reported and dropped.
void function PartyUp_LoadoutsWriteBack()
{
	file.writingBack = true
	OnThreadEnd( function() : ()
	{
		file.writingBack = false
	} )

	wait 3.0
	if ( file.relayJoined || !IsConnected() || !IsLobby() || GetMenuVarBool( "isPrivateMatch" ) || !PartyUp_PersistenceReady() )
		return

	entity player = GetUIPlayer()
	table<string, string> own = {}
	PartyUp_LoadoutsRead( player, own )
	array<string> keys = []
	for ( int i = 0; i < NUM_PERSISTENT_PILOT_LOADOUTS; i++ )
		foreach ( prop in PartyUp_PilotProps() )
			keys.append( "pilot " + i + " " + prop )
	for ( int i = 0; i < NUM_PERSISTENT_TITAN_LOADOUTS; i++ )
		foreach ( prop in PartyUp_TitanProps() )
			keys.append( "titan " + i + " " + prop )

	array<string> send = []
	foreach ( key in keys )
	{
		if ( key in file.pending && ( !( key in own ) || own[ key ] != file.pending[ key ] ) )
			send.append( key )
	}

	foreach ( key in send )
	{
		if ( file.relayJoined || !IsConnected() || !IsLobby() )
			return // left before we finished: the rest stays pending for next time
		ClientCommand( "SetPersistentLoadoutValue " + key + " " + file.pending[ key ] )
		wait SEND_GAP
	}
	if ( file.pendingPilotSpawn >= 0 )
	{
		ClientCommand( "RequestPilotLoadout " + file.pendingPilotSpawn )
		wait SEND_GAP
	}
	if ( file.pendingTitanSpawn >= 0 )
	{
		ClientCommand( "RequestTitanLoadout " + file.pendingTitanSpawn )
		wait SEND_GAP
	}

	wait 2.0
	if ( file.relayJoined || !IsConnected() || !IsLobby() || !PartyUp_PersistenceReady() )
		return
	table<string, string> after = {}
	PartyUp_LoadoutsRead( GetUIPlayer(), after )
	array<string> refused = []
	foreach ( key in send )
	{
		if ( key in after && after[ key ] != file.pending[ key ] && !PartyUp_IsCosmeticKey( key ) )
			refused.append( PartyUp_DescribeKey( key, file.pending[ key ] ) )
	}
	int saved = send.len()
	file.pending = {}
	file.pendingPilotSpawn = -1
	file.pendingTitanSpawn = -1
	file.snapshotAt = -99.0 // re-read our now-updated loadouts
	thread PartyUp_RefreshLoadoutMenus()

	if ( saved == 0 )
		return
	if ( refused.len() == 0 )
	{
		PU_LoadoutNotice( "Saved the loadout changes you made in the private match." )
		return
	}
	array<string> shown = []
	foreach ( item in refused )
	{
		if ( shown.len() == 3 )
			break
		shown.append( item )
	}
	string more = refused.len() > shown.len() ? " and " + ( refused.len() - shown.len() ) + " more" : ""
	PU_LoadoutNotice( "Saved your loadout changes from the private match, except " + PartyUp_JoinList( shown ) + more + ": you haven't unlocked those yourself." )
}

// Every loadout field of the player as the connected server has it ("" on a read error).
void function PartyUp_LoadoutsRead( entity player, table<string, string> into )
{
	try
	{
		for ( int i = 0; i < NUM_PERSISTENT_PILOT_LOADOUTS; i++ )
			foreach ( prop in PartyUp_PilotProps() )
				into[ "pilot " + i + " " + prop ] <- PartyUp_LoadoutValue( player, "pilot", i, prop )
		for ( int i = 0; i < NUM_PERSISTENT_TITAN_LOADOUTS; i++ )
			foreach ( prop in PartyUp_TitanProps() )
				into[ "titan " + i + " " + prop ] <- PartyUp_LoadoutValue( player, "titan", i, prop )
	}
	catch ( ex )
	{
		printt( "[PartyUp] Couldn't read loadouts: " + ex )
	}
}

// Keys ("pilot 2 primary") of every property of each loadout that differs from our snapshot.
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
				commands.append( key )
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
