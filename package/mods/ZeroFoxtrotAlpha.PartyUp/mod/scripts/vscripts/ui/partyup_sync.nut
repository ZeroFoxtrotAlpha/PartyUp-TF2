untyped
// Mods for the server you're going to. If you have them but they're off, they're switched on, like
// Northstar's own server browser does. If you don't have them, Sync and Join gets them from
// Thunderstore through the helper and loads them without restarting the game, so you stay in the
// party. The rest of the party sees who's missing what.
//
// Loading mods restarts the menu scripts, this one too. What has to go on after that waits in the
// party_sync settings, and PartyUp_SyncResume picks it up.

global function PartyUp_SyncThink
global function PartyUp_SyncOffer
global function PartyUp_SyncOffered
global function PartyUp_SyncAndJoin
global function PartyUp_SyncChoose
global function PartyUp_SyncChosen
global function PartyUp_SyncSkipped
global function PartyUp_SyncAsk
global function PartyUp_SyncGet
global function PartyUp_GoWithMods
global function PartyUp_SyncResume
global function PartyUp_MissingMods
global function PartyUp_ModNames
global function PartyUp_ModsWithout
global function PartyUp_MyModList
global function PartyUp_LeaderModsKnown
global function PartyUp_LeaderMods
global function PartyUp_PartyLacks

const int SYNC_RESUME = 90       // seconds: anything older is from a game that closed meanwhile
const float SYNC_ANSWER = 10.0   // for the helper to start
const float SYNC_SETTLED = 5.0
const int SYNC_LINES = 4         // mods listed in a dialog
const string SYNC_CANCELLED = "Cancelled."

struct
{
	// The leader's server we can't follow to yet, and what's missing for it.
	string offered = ""
	array<RequiredModInfo> missing
	bool optional = false // a private match: the leader's mods, which not every match needs
	bool shown = false
	// Sync and Join was picked for this server.
	string chosen = ""
	bool answered = false
	bool accepted = false
	bool cancelled = false
	float idleSince = 0.0
} file

// ---------------------------------------------------------------- which mods

// The mods a server needs that aren't installed in its version. Northstar's own don't count.
array<RequiredModInfo> function PartyUp_MissingMods( array<RequiredModInfo> needs )
{
	array<RequiredModInfo> missing
	foreach ( RequiredModInfo need in needs )
	{
		if ( need.name.find( "Northstar." ) == 0 )
			continue
		bool have = false
		foreach ( ModInfo mod in NSGetModInformation( need.name ) )
		{
			if ( mod.version == need.version )
				have = true
		}
		if ( !have )
			missing.append( need )
	}
	return missing
}

string function PartyUp_ModNames( array<RequiredModInfo> mods )
{
	array<string> names
	foreach ( RequiredModInfo mod in mods )
		names.append( mod.name + " " + mod.version )
	return PartyUp_JoinList( names, ", " )
}

array<RequiredModInfo> function PartyUp_ModsWithout( array<RequiredModInfo> mods, array<RequiredModInfo> without )
{
	array<RequiredModInfo> out
	foreach ( RequiredModInfo mod in mods )
	{
		bool keep = true
		foreach ( RequiredModInfo gone in without )
			keep = keep && gone.name != mod.name
		if ( keep )
			out.append( mod )
	}
	return out
}

// The mods we have that matter to a server, "name/version/1|..." (1: on), for the party. "-" for
// none, so that nothing at all means an older PartyUp.
string function PartyUp_MyModList()
{
	table<string, bool> states = PartyUp_ModStates()
	array<string> list
	foreach ( ModInfo mod in NSGetModsInformation() )
	{
		string key = PartyUp_ModKey( mod.name, mod.version )
		if ( !mod.requiredOnClient || mod.name.find( "Northstar." ) == 0 || mod.name.find( "|" ) != null )
			continue
		string entry = key + "/" + ( states[ key ] ? "1" : "0" )
		if ( !list.contains( entry ) )
			list.append( entry )
	}
	return list.len() == 0 ? "-" : PartyUp_JoinList( list, "|" )
}

// One member's list. onlyOn: just the ones that are switched on.
array<RequiredModInfo> function PartyUp_ReadModList( string text, bool onlyOn )
{
	array<RequiredModInfo> mods
	foreach ( entry in split( text, "|" ) )
	{
		array<string> parts = split( entry, "/" )
		int count = parts.len()
		if ( count < 3 || ( onlyOn && parts[ count - 1 ] != "1" ) )
			continue
		RequiredModInfo mod
		mod.name = parts[ 0 ]
		for ( int i = 1; i < count - 2; i++ )
			mod.name += "/" + parts[ i ]
		mod.version = parts[ count - 2 ]
		mods.append( mod )
	}
	return mods
}

int function PartyUp_LeaderIndex( table st )
{
	foreach ( i, member in expect array( st.members ) )
	{
		if ( member == st.leaderName )
			return i
	}
	return -1
}

bool function PartyUp_LeaderModsKnown( table st )
{
	return PartyUp_ListText( st, "modLists", PartyUp_LeaderIndex( st ) ) != ""
}

// A private match runs with the leader's own mods.
array<RequiredModInfo> function PartyUp_LeaderMods( table st )
{
	return PartyUp_ReadModList( PartyUp_ListText( st, "modLists", PartyUp_LeaderIndex( st ) ), true )
}

// Who else in the party is missing mods for a server: "Thunder needs Some.Mod 1.2.0". Members with
// an older PartyUp don't tell, so they aren't in here.
array<string> function PartyUp_PartyLacks( table st, array<RequiredModInfo> needs )
{
	array<string> out
	foreach ( i, member in expect array( st.members ) )
	{
		string text = PartyUp_ListText( st, "modLists", i )
		if ( member == st.me || text == "" )
			continue
		array<RequiredModInfo> has = PartyUp_ReadModList( text, false )
		array<RequiredModInfo> lacks
		foreach ( RequiredModInfo need in needs )
		{
			bool found = need.name.find( "Northstar." ) == 0
			foreach ( RequiredModInfo mod in has )
				found = found || ( mod.name == need.name && mod.version == need.version )
			if ( !found )
				lacks.append( need )
		}
		if ( lacks.len() > 0 )
			out.append( PartyUp_ShownMember( st, i ) + " needs " + PartyUp_ModNames( lacks ) )
	}
	return out
}

// ---------------------------------------------------------------- the offer

// Following the leader has to wait for these. The party hears about it, too. `quietly`: you just
// said no, or it didn't work, so it isn't asked again until you want it.
void function PartyUp_SyncOffer( string server, array<RequiredModInfo> missing, bool optional, bool quietly = false )
{
	file.offered = server
	file.missing = missing
	file.optional = optional
	file.shown = quietly
	file.chosen = ""
	PU_Command( "NEEDS", PartyUp_ModNames( missing ) )
	if ( quietly )
		return
	PU_LocalNotice( ( optional ? "The leader's match uses mods you don't have: " : "You need mods to follow the leader: " ) + PartyUp_ModNames( missing ) + ". Sync and Join on the Party page gets them." )
	if ( PartyUp_InMatch() )
		RunClientScript( "PartyUp_Announce", "Your Leader's Match Needs Mods", "Open the Party page to sync and join" )
}

// For the Party page: the mods we're offered to get, or "".
string function PartyUp_SyncOffered()
{
	return file.offered == "" ? "" : PartyUp_ModNames( file.missing )
}

// Sync and Join, from the dialog, the Party page or /p sync.
void function PartyUp_SyncAndJoin()
{
	if ( file.offered == "" )
	{
		PU_LocalNotice( "You aren't missing any mods right now." )
		return
	}
	file.chosen = file.offered
	SetConVarBool( "party_follow", true )
	PartyUp_FollowAgain()
}

// A private match can work without the leader's mods. Said once, it counts for these mods until the
// game closes.
void function PartyUp_SyncAnyway()
{
	SetConVarString( "party_sync_skip", PartyUp_ModNames( file.missing ) )
	SetConVarBool( "party_follow", true )
	file.offered = ""
	PU_Command( "NEEDS", "" )
	PartyUp_FollowAgain()
}

bool function PartyUp_SyncSkipped( array<RequiredModInfo> missing )
{
	return GetConVarString( "party_sync_skip" ) == PartyUp_ModNames( missing )
}

void function PartyUp_SyncChoose( string server )
{
	file.chosen = server
}

bool function PartyUp_SyncChosen( string server )
{
	return file.chosen == server
}

void function PartyUp_SyncThink( table st )
{
	string mine = PartyUp_ListText( st, "needsList", PartyUp_MyIndex( st ) )
	bool behind = PartyUp_IsBehind( st )
	// The leader moved on, or we got in some other way.
	if ( file.offered != "" && ( !behind || st.server != file.offered ) )
	{
		file.offered = ""
		file.missing = []
		file.chosen = ""
	}
	// Don't leave the party waiting for something that isn't going on anymore.
	bool busy = file.offered != "" || PartyUp_IsJoining()
	if ( busy )
		file.idleSince = Time()
	else if ( !behind )
		file.chosen = ""
	if ( mine != "" && !busy && ( !behind || fabs( Time() - file.idleSince ) > SYNC_SETTLED ) )
		PU_Command( "NEEDS", "" )

	// Once, where it doesn't get in the way of a match.
	if ( file.offered == "" || file.shown || file.chosen != "" || PartyUp_InMatch() || uiGlobal.isLoading )
		return
	if ( uiGlobal.activeMenu == null || IsDialog( uiGlobal.activeMenu ) )
		return
	file.shown = true
	if ( file.optional )
		PartyUp_SyncDialog( PartyUp_StripColors( file.offered ), file.missing, "Your party leader's match uses mods you don't have.", PartyUp_SyncAndJoin, null, PartyUp_SyncAnyway )
	else
		PartyUp_SyncDialog( PartyUp_StripColors( file.offered ), file.missing, "Your party leader is on a server that needs mods you don't have.", PartyUp_SyncAndJoin )
}

int function PartyUp_MyIndex( table st )
{
	foreach ( i, member in expect array( st.members ) )
	{
		if ( member == st.me )
			return i
	}
	return -1
}

void function PartyUp_SyncDialog( string server, array<RequiredModInfo> missing, string why, void functionref() yes, void functionref() no = null, void functionref() anyway = null )
{
	string list = ""
	foreach ( i, mod in missing )
	{
		if ( i < SYNC_LINES )
			list += "\n" + mod.name + " " + mod.version
	}
	if ( missing.len() > SYNC_LINES )
		list += "\nand " + ( missing.len() - SYNC_LINES ) + " more"
	DialogData dialogData
	dialogData.header = "MODS NEEDED"
	dialogData.message = why + "\n\n" + server + list + "\n\nPartyUp gets them from Thunderstore, turns them on and joins. You stay in your party."
	AddDialogButton( dialogData, "Sync and Join", yes )
	if ( anyway != null )
		AddDialogButton( dialogData, "Join Without Them", anyway )
	AddDialogButton( dialogData, "Not Now", no )
	AddDialogFooter( dialogData, "#A_BUTTON_SELECT" )
	AddDialogFooter( dialogData, "#B_BUTTON_BACK" )
	OpenDialog( dialogData )
}

// For a server you picked yourself: asks, and waits for the answer.
bool function PartyUp_SyncAsk( string server, array<RequiredModInfo> missing )
{
	if ( file.chosen == server )
		return true
	if ( uiGlobal.activeMenu == null )
	{
		PU_LocalNotice( PartyUp_StripColors( server ) + " needs mods you don't have: " + PartyUp_ModNames( missing ) + "." )
		return false
	}
	CloseAllDialogs()
	file.answered = false
	file.accepted = false
	PartyUp_SyncDialog( PartyUp_StripColors( server ), missing, "This server needs mods you don't have.", PartyUp_SyncYes, PartyUp_SyncNo )
	while ( !file.answered && uiGlobal.activeMenu != null && IsDialog( uiGlobal.activeMenu ) )
		WaitFrame()
	WaitFrame() // the button closes the box first
	return file.accepted
}

void function PartyUp_SyncYes()
{
	file.answered = true
	file.accepted = true
}

void function PartyUp_SyncNo()
{
	file.answered = true
}

// ---------------------------------------------------------------- getting them

// Downloads and installs the mods. Returns "" once they're there, or what went wrong.
string function PartyUp_SyncGet( array<RequiredModInfo> missing )
{
	array<string> list
	foreach ( RequiredModInfo mod in missing )
		list.append( mod.name + "/" + mod.version )
	var before = PartyUp_GetStatus().syncRuns
	file.cancelled = false
	PU_Command( "NEEDS", "+" )
	if ( !PU_Command( "SYNC", PartyUp_JoinList( list, "|" ) ) )
		return "Steam isn't connected yet. Try again in a moment."

	bool box = uiGlobal.activeMenu != null
	if ( box )
		PartyUp_SyncProgress()
	string result = ""
	string shown = ""
	float since = Time()
	for ( ;; )
	{
		wait 0.1
		table st = PartyUp_GetStatus()
		if ( file.cancelled )
		{
			PU_Command( "SYNCCANCEL" )
			result = SYNC_CANCELLED
			break
		}
		if ( !st.steam || ( st.syncRuns == before && Time() - since > SYNC_ANSWER ) )
		{
			result = "PartyUp lost its connection to Steam. Try again in a moment."
			break
		}
		if ( st.syncRuns == before )
			continue
		if ( st.sync == "done" )
			break
		if ( st.sync == "failed" )
		{
			result = expect string( st.syncText )
			break
		}
		string text = expect string( st.syncText )
		if ( text != shown && box && uiGlobal.activeMenu == GetMenu( "Dialog" ) )
			Hud_SetText( GetSingleElementByClassname( GetMenu( "Dialog" ), "DialogMessageClass" ), text )
		shown = text
	}
	if ( box && !file.cancelled )
		CloseAllDialogs()
	if ( result != "" )
		file.chosen = ""
	return result
}

void function PartyUp_SyncProgress()
{
	CloseAllDialogs()
	DialogData dialogData
	dialogData.showSpinner = true
	dialogData.forceChoice = true
	dialogData.header = "GETTING MODS"
	dialogData.message = "Looking on Thunderstore"
	AddDialogButton( dialogData, "#CANCEL", PartyUp_SyncCancel )
	AddDialogFooter( dialogData, "#A_BUTTON_SELECT" )
	OpenDialog( dialogData )
}

void function PartyUp_SyncCancel()
{
	file.cancelled = true
}

// ---------------------------------------------------------------- loading them and going

// Every mod we have, "name/version", and whether it's on. The same one can be there twice, installed
// and as a download of Northstar's: then one of the two being on is enough.
table<string, bool> function PartyUp_ModStates()
{
	table<string, bool> states
	foreach ( ModInfo mod in NSGetModsInformation() )
	{
		string key = PartyUp_ModKey( mod.name, mod.version )
		states[ key ] <- mod.enabled || ( key in states && states[ key ] )
	}
	return states
}

string function PartyUp_ModKey( string name, string version )
{
	return name + "/" + version
}

// How our mods have to be for a place that needs these. `others`: also switch off the mods that
// only other servers need.
table<string, bool> function PartyUp_ModsFor( array<RequiredModInfo> needs, bool others )
{
	table<string, bool> want = PartyUp_ModStates()
	foreach ( ModInfo mod in NSGetModsInformation() )
	{
		string key = PartyUp_ModKey( mod.name, mod.version )
		bool core = mod.name.find( "Northstar." ) == 0
		if ( others && mod.requiredOnClient && !core )
			want[ key ] = false
		foreach ( RequiredModInfo need in needs )
		{
			// Two versions of a mod at once turn each other off. Northstar's own fit any server.
			if ( need.name == mod.name )
				want[ key ] = core || need.version == mod.version
		}
	}
	return want
}

// Connects, with the mods this place needs. `fresh`: the ones that were just downloaded. `address`:
// for a private match, or "" for the server Northstar signed us in to.
void function PartyUp_GoWithMods( string server, array<RequiredModInfo> needs, array<RequiredModInfo> fresh, string address, bool others, string ask = "" )
{
	table<string, bool> before = PartyUp_ModStates()
	table<string, bool> want = PartyUp_ModsFor( needs, others )
	foreach ( RequiredModInfo mod in fresh )
	{
		before[ PartyUp_ModKey( mod.name, mod.version ) ] <- false
		want[ PartyUp_ModKey( mod.name, mod.version ) ] <- true
	}
	array<string> changes
	foreach ( key, on in want )
	{
		if ( on != before[ key ] )
			changes.append( key + "/" + ( on ? "0" : "1" ) ) // how it was
	}
	// Most of the time everything is right already, and then nothing has to be loaded.
	if ( changes.len() > 0 && !PartyUp_LoadMods( server, needs, want, changes, fresh.len() > 0, address != "", ask ) )
		return

	if ( address != "" )
		ClientCommand( "connect " + address )
	else
		NSConnectToAuthedServer()
}

// Switches mods and loads them. The menu scripts start over right after this. False if the mods we
// need still aren't on: joining without them only gets us dropped.
bool function PartyUp_LoadMods( string server, array<RequiredModInfo> needs, table<string, bool> want, array<string> changes, bool found, bool relay, string ask )
{
	PU_Command( "MODSWITCHED", PartyUp_JoinList( changes, "|" ) )
	// Loading turns off a mod that's there twice (see copies.rs), so the extra one goes first.
	if ( PU_Command( "MODCOPIES" ) || found )
		NSReloadMods() // forgets those, and finds the new ones
	foreach ( ModInfo mod in NSGetModsInformation() )
	{
		string key = PartyUp_ModKey( mod.name, mod.version )
		if ( key in want && want[ key ] != mod.enabled )
			NSSetModEnabled( mod.name, mod.version, want[ key ] )
	}
	SetConVarString( "party_sync_server", server )
	SetConVarString( "party_sync_ask", ask )
	SetConVarBool( "party_sync_relay", relay )
	SetConVarInt( "party_sync_at", GetUnixTimestamp() )
	ReloadMods() // Northstar's own

	table<string, bool> now = PartyUp_ModStates()
	array<RequiredModInfo> off
	foreach ( RequiredModInfo need in needs )
	{
		string key = PartyUp_ModKey( need.name, need.version )
		if ( need.name.find( "Northstar." ) != 0 && !( key in now && now[ key ] ) )
			off.append( need )
	}
	string problem = off.len() == 0 ? "" : "Northstar didn't turn on " + PartyUp_ModNames( off ) + ". If it's installed twice, remove one of the two on the PartyUp Manager's Mods page."
	SetConVarString( "party_sync_problem", problem )
	return problem == ""
}

// The menu scripts just started. After loading mods we're on our way somewhere.
void function PartyUp_SyncResume()
{
	int at = GetConVarInt( "party_sync_at" )
	SetConVarInt( "party_sync_at", 0 )
	if ( at == 0 || GetUnixTimestamp() - at > SYNC_RESUME )
		return
	string server = GetConVarString( "party_sync_server" )
	bool relay = GetConVarBool( "party_sync_relay" )
	if ( relay )
		PartyUp_LoadoutsRelayJoined( server )
	thread PartyUp_Arrive( server, relay, GetConVarString( "party_sync_ask" ), GetConVarString( "party_sync_problem" ) )
}
