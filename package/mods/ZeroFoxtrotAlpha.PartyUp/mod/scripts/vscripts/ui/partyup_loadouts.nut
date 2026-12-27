untyped
// Your own loadouts in a private match the party leader hosts.
//
// You join it through Steam, without Northstar's sign-in, so the match only has stand-in data for you.
//
// 1. In your own lobby PartyUp remembers your loadouts, and tells the helper.
// 2. When the leader hosts, the helper hands them to the leader's PartyUp over Steam, under a code
//    (plugin/src/loadouts.rs). Your game shows the match that code when it connects, and the match
//    puts them on you before you spawn (server/sv_partyup_loadouts.nut).
// 3. If the leader's PartyUp is older than 1.8.0, your game sends them with commands once you're in.
// 4. What you change during the match counts on the next map, and is written to your own loadouts
//    when you're back in your own lobby.

global function PartyUp_LoadoutsThink
global function PartyUp_LoadoutsRemember
global function PartyUp_LoadoutsRelayJoined
global function PartyUp_LoadoutsLeftRelay
global function PartyUp_LoadoutsLook

const float READ_EVERY = 10.0
const float READ_IN_MENUS = 2.0      // while a menu is open, you may be changing one right now
const float DATA_LIMIT = 20.0        // how long the match's data for us may take to arrive
const float GIVEN_LIMIT = 5.0        // and then our loadouts in it
const float JOIN_LIMIT = 30.0
const float APPLY_SETTLE = 2.0       // after a map loads, give the match's data a moment
// Servers kick a client that sends too many console commands a second ("Sent too many stringcmd
// commands"), and the game sends its own on join too. So values go several to a command, one
// command at a time with a gap: about 6 commands a second.
const float SEND_GAP = 0.15
const int PACK_MAX_CHARS = 200       // one packed command stays well under the command length limit
// The game splits a command into at most 64 pieces and drops the rest, so a packed command
// holds at most this many values (5 pieces each: kind, index, property, value, "|").
const int PACK_MAX_VALUES = 11
const int SHOWN_ITEMS = 3

struct
{
	// Every value's name ("pilot 0 primary") and where the game keeps it, in the order of
	// sh_partyup_loadouts.nut. The arrays below go by the same numbers.
	array<string> keys
	array<string> paths

	// Our own, empty until we've seen them, and which loadouts are in use.
	array<string> mine
	int pilot = 0
	int titan = 0
	string text = "" // the same as one line
	string told = "" // what the helper knows
	var toldHelper = 0
	bool restored = false
	float readAt = -99.0
	var lastMenu = null

	// On our way to the leader's match, or in it.
	bool relayJoined = false
	float joinedAt = -99.0
	string serverAtJoin = ""
	bool sawReconnect = false // the connect has taken us off the server we were on
	string relayServer = ""   // the match's name, to notice when we're somewhere else
	int doneLoad = -1         // the map that has our loadouts
	bool applying = false
	// We were in the leader's match and may still be: what the game says about us isn't ours.
	int standInLoad = -1

	// What the match had for us when we last looked, to notice changes.
	array<string> there
	int therePilot = -1
	int thereTitan = -1

	// Changes made in the leader's match, by number, until they're in our own loadouts.
	table<int, string> pending
	int pendingPilot = -1
	int pendingTitan = -1
	bool writingBack = false
} file

// ---------------------------------------------------------------- where we are

// The join to the leader's match starts. `code`: what the match knows our loadouts by, or "".
void function PartyUp_LoadoutsRelayJoined( string code )
{
	file.relayJoined = true
	file.joinedAt = Time()
	file.serverAtJoin = PartyUp_CurrentServer() // "" in our own lobby
	file.sawReconnect = false
	file.relayServer = ""
	file.doneLoad = -1
	file.there = []
	SetConVarString( "party_code", code )
}

// Whatever comes next isn't the leader's match, so our loadouts must not be pushed there, and no
// server gets the code. Changes made in the match stay pending.
void function PartyUp_LoadoutsLeftRelay()
{
	if ( file.relayJoined && file.sawReconnect )
		file.standInLoad = PartyUp_LevelCount()
	file.relayJoined = false
	file.sawReconnect = false
	file.relayServer = ""
	file.doneLoad = -1
	file.there = []
	if ( GetConVarString( "party_code" ) != "" )
		SetConVarString( "party_code", "" )
}

void function PartyUp_LoadoutsThink( table st )
{
	if ( !file.restored )
		PartyUp_LoadoutsRestore()
	if ( file.text != "" && st.steam == true && ( file.text != file.told || st.helperId != file.toldHelper ) && PU_Command( "LOADOUT", file.text ) )
	{
		file.told = file.text
		file.toldHelper = st.helperId
	}

	if ( file.relayJoined )
		PartyUp_LoadoutsCheckRelay( st )
	if ( !file.relayJoined )
	{
		PartyUp_LoadoutsAtHome()
		return
	}
	// It got through after we connected.
	if ( st.code != "" && GetConVarString( "party_code" ) != st.code )
		SetConVarString( "party_code", expect string( st.code ) )

	if ( file.applying || !file.sawReconnect || !IsConnected() || !IsFullyConnected() )
		return
	if ( PartyUp_LevelCount() == file.doneLoad )
		PartyUp_LoadoutsWatch()
	else
		thread PartyUp_LoadoutsArrive( PartyUp_LevelCount() )
}

// Is it still the leader's match we're in, or on the way to?
void function PartyUp_LoadoutsCheckRelay( table st )
{
	bool over = !PartyUp_LeaderHosts( st ) // or on a public server by now, or we left the party
	if ( file.sawReconnect && file.relayServer != "" && IsConnected() && IsFullyConnected() )
	{
		string here = PartyUp_CurrentServer()
		over = over || ( here != "" && here != file.relayServer )
	}
	// Until the connect has taken us off the server we were on, we're still on that one: never apply
	// there. A different server name counts too, a fast load can be over before we look.
	if ( !file.sawReconnect )
	{
		if ( !IsConnected() || !IsFullyConnected() || PartyUp_CurrentServer() != file.serverAtJoin )
			file.sawReconnect = true
		else if ( fabs( Time() - file.joinedAt ) > JOIN_LIMIT )
			over = true // it never happened
	}
	if ( over || ( file.sawReconnect && PartyUp_InMainLobby() ) )
		PartyUp_LoadoutsLeftRelay()
}

// ---------------------------------------------------------------- our own data

// Anywhere but the leader's match: remember our loadouts now and then, and right after a menu.
void function PartyUp_LoadoutsAtHome()
{
	if ( file.writingBack || !IsConnected() || !IsFullyConnected() )
		return
	if ( PartyUp_InMainLobby() && ( file.pending.len() > 0 || file.pendingPilot >= 0 || file.pendingTitan >= 0 ) )
	{
		thread PartyUp_LoadoutsWriteBack()
		return
	}
	bool turned = uiGlobal.activeMenu != file.lastMenu
	file.lastMenu = uiGlobal.activeMenu
	if ( fabs( Time() - file.readAt ) >= ( turned ? READ_IN_MENUS : READ_EVERY ) )
		PartyUp_LoadoutsRemember()
}

void function PartyUp_LoadoutsRemember()
{
	if ( file.relayJoined || !PartyUp_PersistenceReady() )
		return
	if ( PartyUp_InMainLobby() || PartyUp_LevelCount() != file.standInLoad )
		file.standInLoad = -1
	if ( file.standInLoad != -1 || PartyUp_LoadoutsGiven() )
		return // still in the leader's match
	file.readAt = Time()
	array<string> now = PartyUp_LoadoutsRead()
	if ( now.len() == 0 )
		return
	// Changes from the leader's match that aren't saved yet count, so the next one has them too.
	foreach ( i, value in file.pending )
		now[ i ] = value
	int pilot = file.pendingPilot >= 0 ? file.pendingPilot : PartyUp_LoadoutInUse( "pilot" )
	int titan = file.pendingTitan >= 0 ? file.pendingTitan : PartyUp_LoadoutInUse( "titan" )
	if ( pilot == file.pilot && titan == file.titan && PartyUp_SameValues( now, file.mine ) )
		return
	file.mine = now
	file.pilot = pilot
	file.titan = titan
	PartyUp_LoadoutsChanged()
}

// Writes them down, for the helper and for when the menu scripts start over.
void function PartyUp_LoadoutsChanged()
{
	string text = PartyUp_LoadoutsHead() + file.pilot + " " + file.titan
	string part = ""
	foreach ( i, value in file.mine )
	{
		part += " " + PartyUp_Written( value )
		if ( part.len() < 300 )
			continue
		text += part
		part = ""
	}
	file.text = text + part
	PU_Keep( "loadouts", file.text )

	string pending = file.pendingPilot + " " + file.pendingTitan
	foreach ( i, value in file.pending )
		pending += " " + i + " " + PartyUp_Written( value )
	PU_Keep( "pending", pending )
}

// Nearly all of them are the game's own names for things, which need nothing done to them.
string function PartyUp_Written( string value )
{
	if ( value.find( "mp_" ) == 0 || value.len() < 2 || value == "none" )
		return value
	return PartyUp_EscapeValue( value )
}

// The menu scripts just started. After Sync and Join we're on our way to the leader's match, and
// won't see our own data again before that.
void function PartyUp_LoadoutsRestore()
{
	file.restored = true
	for ( int i = 0; i < NUM_PERSISTENT_PILOT_LOADOUTS; i++ )
		PartyUp_LoadoutsList( "pilot", i, PartyUp_PilotProps() )
	for ( int i = 0; i < NUM_PERSISTENT_TITAN_LOADOUTS; i++ )
		PartyUp_LoadoutsList( "titan", i, PartyUp_TitanProps() )

	string text = PU_Kept( "loadouts" )
	array<string> kept = split( text, " " )
	if ( text.find( PartyUp_LoadoutsHead() ) != 0 || kept.len() != PARTY_LOADOUTS_HEAD + file.keys.len() )
		return
	file.text = text
	file.pilot = maxint( PartyUp_Index( kept[ 5 ] ), 0 )
	file.titan = maxint( PartyUp_Index( kept[ 6 ] ), 0 )
	for ( int i = PARTY_LOADOUTS_HEAD; i < kept.len(); i++ )
		file.mine.append( PartyUp_UnescapeValue( kept[ i ] ) )

	array<string> pending = split( PU_Kept( "pending" ), " " )
	if ( pending.len() < 2 )
		return
	file.pendingPilot = PartyUp_Index( pending[ 0 ] )
	file.pendingTitan = PartyUp_Index( pending[ 1 ] )
	for ( int i = 2; i + 1 < pending.len(); i += 2 )
	{
		int number = PartyUp_Index( pending[ i ] )
		if ( number >= 0 && number < file.keys.len() )
			file.pending[ number ] <- PartyUp_UnescapeValue( pending[ i + 1 ] )
	}
}

void function PartyUp_LoadoutsList( string kind, int index, array<string> props )
{
	foreach ( string prop in props )
	{
		file.keys.append( kind + " " + index + " " + prop )
		file.paths.append( kind + "Loadouts[" + index + "]." + prop )
	}
}

// ---------------------------------------------------------------- reading

bool function PartyUp_PersistenceReady()
{
	if ( !IsConnected() || GetUIPlayer() == null )
		return false
	return IsPersistenceAvailable()
}

// The match put our loadouts on us.
bool function PartyUp_LoadoutsGiven()
{
	return PartyUp_PersistenceReady() && GetUIPlayer().GetPersistentVarAsInt( PARTY_LOADOUTS_IN ) != 0
}

int function PartyUp_LoadoutInUse( string kind )
{
	return GetUIPlayer().GetPersistentVarAsInt( kind + "SpawnLoadout.index" )
}

// Every value the way the server we're on has it, or nothing if they can't be read right now.
array<string> function PartyUp_LoadoutsRead()
{
	array<string> values
	if ( !PartyUp_PersistenceReady() )
		return values
	entity player = GetUIPlayer()
	try
	{
		foreach ( string path in file.paths )
			values.append( PartyUp_LoadoutText( player.GetPersistentVar( path ) ) )
	}
	catch ( ex )
	{
		printt( "[Party] Couldn't read loadouts: " + ex )
		values.clear()
	}
	return values
}

string function PartyUp_LoadoutText( var value )
{
	if ( value == null )
		return "none"
	if ( type( value ) == "bool" )
		return value ? "1" : "0"
	string text = string( value )
	// Commands split at quotes and semicolons, so names do without.
	if ( text.find( "\"" ) != null )
		text = StringReplace( text, "\"", "'", true )
	if ( text.find( ";" ) != null )
		text = StringReplace( text, ";", ",", true )
	return text == "" ? "none" : text
}

bool function PartyUp_SameValues( array<string> a, array<string> b )
{
	if ( a.len() != b.len() )
		return false
	foreach ( i, value in a )
	{
		if ( value != b[ i ] )
			return false
	}
	return true
}

// ---------------------------------------------------------------- in the leader's match

// A map of the leader's match just loaded.
void function PartyUp_LoadoutsArrive( int load )
{
	file.applying = true
	OnThreadEnd( function() : ()
	{
		file.applying = false
	} )
	float until = 0.0

	if ( file.mine.len() == 0 && PartyUp_IsSeat() )
	{
		// The very first time, and player one has none yet either: they start with the match's.
		until = Time() + DATA_LIMIT
		while ( Time() < until && file.mine.len() == 0 )
		{
			wait 0.5
			file.mine = PartyUp_LoadoutsRead()
		}
		if ( file.mine.len() > 0 )
			PartyUp_LoadoutsChanged()
	}
	if ( file.mine.len() == 0 )
	{
		file.doneLoad = load
		PU_LocalNotice( Localize( "#PU_LOADOUTS_COULDNT_BRING_YOUR_LOADOUTS_INTO" ) )
		return
	}
	until = Time() + DATA_LIMIT
	while ( Time() < until && !PartyUp_PersistenceReady() )
		wait 0.5
	if ( GetConVarString( "party_code" ) != "" )
	{
		until = Time() + GIVEN_LIMIT
		while ( Time() < until && !PartyUp_LoadoutsGiven() )
			wait 0.25
	}
	bool given = PartyUp_LoadoutsGiven()
	if ( !given )
		wait APPLY_SETTLE
	if ( !PartyUp_StillThere( load ) )
		return
	// Only ever into the leader's match: a public server would keep them.
	string here = PartyUp_CurrentServer()
	if ( file.relayServer == "" )
		file.relayServer = here
	else if ( here != "" && here != file.relayServer )
		return

	bool first = file.there.len() == 0
	if ( given && !first )
	{
		// The match kept our data from the map before, with whatever we changed on it.
		PartyUp_LoadoutsCompare()
		file.doneLoad = load
		return
	}
	bool sent = false
	if ( !given )
	{
		array<int> different = PartyUp_LoadoutsDifferent( PartyUp_LoadoutsRead() )
		sent = different.len() > 0
		if ( sent && !PartyUp_LoadoutsSendAll( different, load ) )
			return
	}

	// The game's menus keep a copy of your loadouts from when the map loaded, and nothing refreshes it
	// when the server changes them. In its own thread, so a problem there can't stop the rest.
	thread PartyUp_RefreshLoadoutMenus()
	array<string> now = PartyUp_LoadoutsRead()
	if ( now.len() == 0 )
		return
	file.there = now
	file.therePilot = PartyUp_LoadoutInUse( "pilot" )
	file.thereTitan = PartyUp_LoadoutInUse( "titan" )
	file.lastMenu = uiGlobal.activeMenu
	file.readAt = Time()
	file.doneLoad = load
	PartyUp_LoadoutsReport( now, sent, given )
}

// Says that they're in, or what isn't.
void function PartyUp_LoadoutsReport( array<string> now, bool sent, bool given )
{
	array<string> refused
	foreach ( i, value in now )
	{
		if ( value != file.mine[ i ] && !PartyUp_IsCosmeticKey( file.keys[ i ] ) )
			refused.append( PartyUp_DescribeKey( file.keys[ i ], file.mine[ i ] ) )
	}
	if ( refused.len() == 0 )
	{
		PU_LocalNotice( sent ? Localize( "#PU_LOADOUTS_YOUR_LOADOUTS_ARE_READY_FOR" ) : Localize( "#PU_LOADOUTS_YOUR_LOADOUTS_ARE_READY_FOR_THIS_MATCH" ) )
		return
	}
	string why = !given && GetConVarBool( "ns_progression_enabled" )
		? Localize( "#PU_LOADOUTS_THE_HOST_MAY_BE_ON" )
		: Localize( "#PU_LOADOUTS_THE_HOSTS_SERVER_DOESNT_HAVE" )
	PU_LocalNotice( refused.len() == 1 ? Localize( "#PU_LOADOUTS_YOUR_LOADOUTS_ARE_READY_BUT", PartyUp_SomeOf( refused ), why )
		: Localize( "#PU_LOADOUTS_YOUR_LOADOUTS_ARE_READY_BUT_ITEMS_COULDN", refused.len(), PartyUp_SomeOf( refused ), why ) )
}

// Changes you made since we last looked: while a menu is open, right after it closes, and now and then.
void function PartyUp_LoadoutsWatch()
{
	bool turned = uiGlobal.activeMenu != file.lastMenu
	file.lastMenu = uiGlobal.activeMenu
	if ( turned || fabs( Time() - file.readAt ) >= ( uiGlobal.activeMenu == null ? READ_EVERY : READ_IN_MENUS ) )
		PartyUp_LoadoutsCompare()
}

// Right now, if this is the match they're in.
void function PartyUp_LoadoutsLook()
{
	if ( file.relayJoined && !file.applying && IsConnected() && IsFullyConnected() && PartyUp_LevelCount() == file.doneLoad )
		PartyUp_LoadoutsCompare()
}

void function PartyUp_LoadoutsCompare()
{
	file.readAt = Time()
	array<string> now = PartyUp_LoadoutsRead()
	if ( now.len() == 0 || now.len() != file.there.len() )
		return
	bool changed = false
	foreach ( i, value in now )
	{
		if ( value == file.there[ i ] )
			continue
		file.there[ i ] = value
		file.mine[ i ] = value
		file.pending[ i ] <- value
		changed = true
	}
	int pilot = PartyUp_LoadoutInUse( "pilot" )
	int titan = PartyUp_LoadoutInUse( "titan" )
	if ( pilot != file.therePilot )
	{
		file.therePilot = pilot
		file.pilot = pilot
		file.pendingPilot = pilot
		changed = true
	}
	if ( titan != file.thereTitan )
	{
		file.thereTitan = titan
		file.titan = titan
		file.pendingTitan = titan
		changed = true
	}
	if ( changed )
		PartyUp_LoadoutsChanged()
}

// ---------------------------------------------------------------- sending them with commands

bool function PartyUp_StillThere( int load )
{
	return file.relayJoined && file.sawReconnect && PartyUp_LevelCount() == load && PartyUp_PersistenceReady()
}

// The values of every loadout that isn't ours yet. A whole loadout at a time: changing a weapon
// resets what's on it.
array<int> function PartyUp_LoadoutsDifferent( array<string> now )
{
	array<int> out
	if ( now.len() != file.mine.len() )
		return out
	int pilots = PartyUp_PilotProps().len()
	int titans = PartyUp_TitanProps().len()
	int at = 0
	while ( at < now.len() )
	{
		int end = at + ( at < NUM_PERSISTENT_PILOT_LOADOUTS * pilots ? pilots : titans )
		bool differs = false
		for ( int i = at; i < end && !differs; i++ )
			differs = now[ i ] != file.mine[ i ]
		for ( int i = at; i < end && differs; i++ )
			out.append( i )
		at = end
	}
	return out
}

// False if the match went away meanwhile.
bool function PartyUp_LoadoutsSendAll( array<int> values, int load )
{
	if ( IsLobby() )
		PU_LocalNotice( Localize( "#PU_LOADOUTS_SENDING_YOUR_LOADOUTS_TO_THE", values.len() ) )
	// First through the host's PartyUp, several to a command: it skips the "is it unlocked" check, so
	// gear above the stand-in data's level 1 works with progression on.
	if ( !PartyUp_LoadoutsSendPacked( values, load ) )
		return false
	// PartyUp 1.6.0 only knows the command with one value, and a host without PartyUp only the game's.
	array<int> retry = PartyUp_LoadoutsStillDifferent( values )
	if ( !PartyUp_LoadoutsSend( "PartyUp_Loadout ", retry, load ) )
		return false
	if ( retry.len() > 0 )
		retry = PartyUp_LoadoutsStillDifferent( retry )
	if ( !PartyUp_LoadoutsSend( "SetPersistentLoadoutValue ", retry, load ) || !PartyUp_StillThere( load ) )
		return false

	ClientCommand( "RequestPilotLoadout " + file.pilot )
	ClientCommand( "RequestTitanLoadout " + file.titan )
	wait( retry.len() > 0 ? 2.0 : 0.5 )
	return PartyUp_StillThere( load )
}

// After giving the server a moment.
array<int> function PartyUp_LoadoutsStillDifferent( array<int> values )
{
	wait 2.0
	array<int> out
	array<string> now = PartyUp_LoadoutsRead()
	foreach ( i in values )
	{
		if ( i < now.len() && now[ i ] != file.mine[ i ] )
			out.append( i )
	}
	return out
}

bool function PartyUp_LoadoutsSend( string command, array<int> values, int load )
{
	foreach ( i in values )
	{
		if ( !PartyUp_StillThere( load ) )
			return false
		ClientCommand( command + file.keys[ i ] + " " + file.mine[ i ] )
		wait SEND_GAP
	}
	return true
}

// "PartyUp_Loadouts <key> <value> | <key> <value> | ...", as many as fit in one command.
bool function PartyUp_LoadoutsSendPacked( array<int> values, int load )
{
	string pack = ""
	int count = 0
	int shown = 0 // progress in party chat at 25%, 50% and 75%
	for ( int i = 0; i <= values.len(); i++ )
	{
		string entry = i < values.len() ? file.keys[ values[ i ] ] + " " + PartyUp_EscapeValue( file.mine[ values[ i ] ] ) : ""
		if ( pack != "" && ( entry == "" || count >= PACK_MAX_VALUES || pack.len() + entry.len() + 3 > PACK_MAX_CHARS ) )
		{
			if ( !PartyUp_StillThere( load ) )
				return false
			ClientCommand( "PartyUp_Loadouts " + pack )
			pack = ""
			count = 0
			int quarter = i * 4 / values.len()
			if ( IsLobby() && values.len() >= 30 && quarter > shown && quarter < 4 )
			{
				shown = quarter
				PU_LocalNotice( Localize( "#PU_LOADOUTS_LOADOUTS_SENT", ( shown * 25 ) ) )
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

void function PartyUp_RefreshLoadoutMenus()
{
	try
	{
		UpdateCachedLoadouts_Delayed()
	}
	catch ( err )
	{
		printt( "[Party] Couldn't refresh the loadout menus: " + err )
	}
}

// ---------------------------------------------------------------- back home

// In our own lobby after the leader's match: write the changes made there to our own loadouts, with
// the game's own command, like an edit in the loadout menu. Parents go before their children.
// Anything the game refuses here (gear we haven't unlocked ourselves) is reported and dropped.
void function PartyUp_LoadoutsWriteBack()
{
	file.writingBack = true
	OnThreadEnd( function() : ()
	{
		file.writingBack = false
	} )

	wait 3.0
	array<string> own = PartyUp_LoadoutsRead()
	if ( own.len() == 0 || !PartyUp_InMainLobby() )
		return
	array<int> send
	foreach ( i, value in own )
	{
		if ( i in file.pending && file.pending[ i ] != value )
			send.append( i )
	}
	foreach ( i in send )
	{
		if ( file.relayJoined || !PartyUp_InMainLobby() )
			return // left before we finished: the rest stays pending for next time
		ClientCommand( "SetPersistentLoadoutValue " + file.keys[ i ] + " " + file.pending[ i ] )
		wait SEND_GAP
	}
	if ( file.pendingPilot >= 0 )
		ClientCommand( "RequestPilotLoadout " + file.pendingPilot )
	if ( file.pendingTitan >= 0 )
		ClientCommand( "RequestTitanLoadout " + file.pendingTitan )

	wait 2.0
	own = PartyUp_LoadoutsRead()
	if ( own.len() == 0 || file.relayJoined || !PartyUp_InMainLobby() )
		return
	array<string> refused
	foreach ( i in send )
	{
		if ( own[ i ] != file.pending[ i ] && !PartyUp_IsCosmeticKey( file.keys[ i ] ) )
			refused.append( PartyUp_DescribeKey( file.keys[ i ], file.pending[ i ] ) )
	}
	file.pending = {}
	file.pendingPilot = -1
	file.pendingTitan = -1
	file.mine = own
	PartyUp_LoadoutsChanged()
	file.readAt = -99.0
	thread PartyUp_RefreshLoadoutMenus()

	if ( send.len() > 0 && refused.len() == 0 )
		PU_LocalNotice( Localize( "#PU_LOADOUTS_SAVED_THE_LOADOUT_CHANGES_YOU" ) )
	else if ( refused.len() > 0 )
		PU_LocalNotice( refused.len() == 1 ? Localize( "#PU_LOADOUTS_SAVED_YOUR_LOADOUT_CHANGES_FROM", PartyUp_SomeOf( refused ) )
			: Localize( "#PU_LOADOUTS_SAVED_YOUR_LOADOUT_CHANGES_FROM_THE_PRIV", PartyUp_SomeOf( refused ) ) )
}

// ---------------------------------------------------------------- words

// Values the server may change on its own when it fixes skin and camo pairs: not worth reporting.
bool function PartyUp_IsCosmeticKey( string key )
{
	array<string> looks = [ "skinindex", "camoindex", "decalindex" ]
	foreach ( look in looks )
	{
		if ( key.tolower().find( look ) != null )
			return true
	}
	return false
}

// "pilot 2 primary" and "mp_weapon_r97" as "pilot loadout 3 primary (mp_weapon_r97)".
string function PartyUp_DescribeKey( string key, string value )
{
	array<string> parts = split( key, " " )
	return Localize( "#PU_LOADOUTS_LOADOUT", parts[ 0 ], ( PartyUp_Index( parts[ 1 ] ) + 1 ), parts[ 2 ], value )
}

// The first few, and how many more.
string function PartyUp_SomeOf( array<string> all )
{
	array<string> shown
	foreach ( item in all )
	{
		if ( shown.len() < SHOWN_ITEMS )
			shown.append( item )
	}
	string list = PartyUp_JoinList( shown, ", " )
	return all.len() > shown.len() ? Localize( "#PU_LOADOUTS_AND_MORE", list, ( all.len() - shown.len() ) ) : list
}
