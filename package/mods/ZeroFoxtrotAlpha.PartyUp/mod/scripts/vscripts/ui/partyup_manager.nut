untyped
// Joins the server picked in the PartyUp Manager, and tells the manager where you are. They talk
// through two small files in this mod's save folder: the manager writes a request, and PartyUp
// takes it and writes the state. The manager looks for this script to know it can do that.

global function PartyUp_ManagerThink
global function PartyUp_ManagerAsk
global function PartyUp_ManagerOnTheWay
global function PartyUp_ManagerArrived

const string JOIN_FILE = "manager-join.json"
const string STATE_FILE = "manager-state.json"
const int REQUEST_LASTS = 600 // seconds: an older one is from a start that never got to the menu
const float SIGN_IN_TIME = 60.0
const float LOAD_TIME = 180.0

struct
{
	bool look = false
	string written = ""

	// The last request taken, and how it's going: "", "joining", "asking", "joined" or "failed".
	string ask = ""
	string step = ""
	string why = ""
	string shown = ""
	bool cancelled = false
	bool leave = false
	bool sync = false // get the mods it needs without asking
} file

// Called twice a second; once is enough here.
void function PartyUp_ManagerThink( table st )
{
	file.look = !file.look
	if ( !file.look )
		return
	if ( !PartyUp_ManagerBusy() && NSDoesFileExist( JOIN_FILE ) )
		NSLoadJSONFile( JOIN_FILE, PartyUp_ManagerAsked, PartyUp_ManagerUnreadable )
	PartyUp_ManagerReport( st )
}

bool function PartyUp_ManagerBusy()
{
	return file.step == "joining" || file.step == "asking"
}

// ---------------------------------------------------------------- the request

void function PartyUp_ManagerUnreadable()
{
	NSDeleteFile( JOIN_FILE )
}

void function PartyUp_ManagerAsked( table request )
{
	// Each request is used once, so a crash or a restart never joins on its own.
	NSDeleteFile( JOIN_FILE )
	array<string> texts = [ "ask", "id", "name", "password" ]
	foreach ( key in texts )
	{
		if ( !( key in request ) || type( request[ key ] ) != "string" )
			return
	}
	string ask = expect string( request.ask )
	if ( ask == file.ask || PartyUp_ManagerBusy() )
		return
	if ( !( "at" in request ) || type( request.at ) != "int" || GetUnixTimestamp() - expect int( request.at ) > REQUEST_LASTS )
		return
	file.ask = ask
	file.cancelled = false
	file.shown = PartyUp_ShownServer( expect string( request.name ) )
	file.sync = "sync" in request && request.sync == true
	PartyUp_ManagerStep( "joining" )
	thread PartyUp_ManagerJoin( expect string( request.id ), expect string( request.name ), expect string( request.password ) )
}

void function PartyUp_ManagerJoin( string id, string name, string password )
{
	printt( "[Party] The PartyUp Manager asked to join " + file.shown )
	if ( !PartyUp_ManagerToLobby() )
		return

	// Same rules as Server Browser: only the leader picks, once everyone's ready.
	bool follower = PartyUp_IsFollower()
	CloseAllDialogs()
	if ( !PartyUp_MayPickServer() )
	{
		PartyUp_ManagerStep( "failed", follower ? Localize( "#PU_YOUR_PARTY_LEADER_PICKS_THE" ) : Localize( "#PU_MANAGER_NOT_EVERYONE_IN_YOUR_PARTY" ) )
		return
	}
	if ( PartyUp_InRemoteGame() && !PartyUp_ManagerMayLeave() )
	{
		PartyUp_ManagerStep( "" )
		return
	}

	PartyUp_ManagerStep( "joining" )
	PartyUp_ManagerConnecting()
	// The manager showed which mods this one needs, so that isn't asked again.
	if ( file.sync )
		PartyUp_SyncChoose( name )
	if ( !PartyUp_JoinServerWith( name, id, password, PartyUp_ManagerCancelled, PartyUp_ManagerDone ) )
		PartyUp_ManagerFailed( Localize( "#PU_MANAGER_PARTYUP_IS_ALREADY_JOINING_A" ) )
}

// From the main menu to the lobby, the way Launch Northstar does it. Joining needs the lobby first.
// False if that didn't work or you cancelled it.
bool function PartyUp_ManagerToLobby()
{
	float since = Time()
	while ( !IsConnected() && !uiGlobal.isLoading )
	{
		bool signedIn = NSIsMasterServerAuthenticated() || GetConVarBool( "ns_auth_allow_insecure" )
		if ( signedIn && uiGlobal.activeMenu != null && !uiGlobal.playingVideo )
			break
		// Northstar's first-start question can be open as long as it likes.
		if ( GetConVarInt( "ns_has_agreed_to_send_token" ) == 0 )
			since = Time()
		if ( Time() - since > SIGN_IN_TIME )
		{
			PartyUp_ManagerFailed( Localize( "#PU_MANAGER_NORTHSTAR_COULDNT_SIGN_IN_RESTART" ) )
			return false
		}
		wait 0.1
	}

	// Unless you pressed Launch Northstar yourself.
	if ( !IsConnected() && !uiGlobal.isLoading )
	{
		PartyUp_ManagerConnecting()
		PartyUp_PrefetchServers()
		SetConVarString( "communities_hostname", "" )
		NSTryAuthWithLocalServer()
		while ( NSIsAuthenticatingWithServer() )
			WaitFrame()
		if ( file.cancelled )
			return false
		if ( !NSWasAuthSuccessful() )
		{
			PartyUp_ManagerFailed( NSGetAuthFailReason() )
			return false
		}
		NSCompleteAuthWithLocalServer()
		if ( GetConVarString( "mp_gamemode" ) == "solo" )
			SetConVarString( "mp_gamemode", "tdm" )
		CloseAllDialogs()
		ClientCommand( "setplaylist tdm" )
		ClientCommand( "map mp_lobby" )
	}

	float until = Time() + LOAD_TIME
	bool loaded = false
	while ( uiGlobal.isLoading || !IsFullyConnected() || ( IsLobby() && uiGlobal.activeMenu == null ) )
	{
		loaded = true
		if ( Time() > until )
		{
			PartyUp_ManagerFailed( Localize( "#PU_MANAGER_THE_LOBBY_DIDNT_LOAD" ) )
			return false
		}
		wait 0.1
	}
	// Let the lobby open its own menus first.
	if ( loaded )
		wait 1.0
	return true
}

// In a match, or a private match lobby: ask before leaving it.
bool function PartyUp_ManagerMayLeave()
{
	PartyUp_ManagerStep( "asking" )
	file.leave = false
	bool party = expect array( PartyUp_GetStatus().members ).len() > 1
	DialogData dialogData
	dialogData.header = Localize( "#PU_MANAGER_LEAVE_THIS_MATCH" )
	dialogData.message = party ? Localize( "#PU_MANAGER_YOU_PICKED_IN_THE_PARTYUP", file.shown ) : Localize( "#PU_MANAGER_YOU_PICKED_IN_THE_PARTYUP_MANAGER", file.shown )
	AddDialogButton( dialogData, Localize( "#PU_MANAGER_LEAVE_AND_JOIN" ), PartyUp_ManagerLeave )
	AddDialogButton( dialogData, Localize( "#PU_STAY_HERE" ) )
	OpenDialog( dialogData )
	while ( !file.leave && uiGlobal.activeMenu != null && IsDialog( uiGlobal.activeMenu ) )
		WaitFrame()
	WaitFrame() // the button closes the box first
	return file.leave
}

void function PartyUp_ManagerLeave()
{
	file.leave = true
}

void function PartyUp_ManagerConnecting()
{
	CloseAllDialogs()
	DialogData dialogData
	dialogData.showSpinner = true
	dialogData.forceChoice = true
	dialogData.header = "#CONNECTING"
	dialogData.message = Localize( "#PU_MANAGER_JOINING", file.shown )
	AddDialogButton( dialogData, "#CANCEL", PartyUp_ManagerCancel )
	AddDialogFooter( dialogData, "#A_BUTTON_SELECT" )
	OpenDialog( dialogData )
}

void function PartyUp_ManagerCancel()
{
	file.cancelled = true
	PartyUp_ManagerStep( "" )
}

bool function PartyUp_ManagerCancelled()
{
	return file.cancelled
}

// The game has its own box for a connection that fails, so that one isn't shown twice.
void function PartyUp_ManagerDone( string shown, string problem, bool told )
{
	if ( problem == "" )
		PartyUp_ManagerStep( "joined" )
	else if ( told )
		PartyUp_ManagerStep( "failed", problem )
	else
		PartyUp_ManagerFailed( problem )
}

// The request that's going on right now, or "".
string function PartyUp_ManagerAsk()
{
	return file.step == "joining" ? file.ask : ""
}

// Mods were loaded for it, which started the menu scripts over.
void function PartyUp_ManagerOnTheWay( string ask, string shown )
{
	file.ask = ask
	file.shown = shown
	PartyUp_ManagerStep( "joining" )
}

void function PartyUp_ManagerArrived( string problem )
{
	PartyUp_ManagerDone( file.shown, problem, true )
}

void function PartyUp_ManagerFailed( string problem )
{
	printt( "[Party] Couldn't join: " + problem )
	PartyUp_ManagerStep( "failed", problem )
	CloseAllDialogs()
	PartyUp_ShowJoinProblem( file.shown, problem )
}

// ---------------------------------------------------------------- the state

void function PartyUp_ManagerStep( string step, string why = "" )
{
	file.step = step
	file.why = why
}

// Written when something changed: where you are, who's in the party, and how a request is going.
void function PartyUp_ManagerReport( table st )
{
	string where = "lobby"
	string server = ""
	if ( uiGlobal.isLoading )
		where = "loading"
	else if ( !IsConnected() )
		where = "menu"
	else if ( PartyUp_InMatch() )
		where = "match"
	else if ( !IsLobby() )
		where = "campaign"
	else if ( PartyUp_InRemoteGame() )
		where = "private"
	if ( where == "match" || where == "private" )
		server = PartyUp_InOwnMatch() ? Localize( "#PU_MANAGER_YOUR_PRIVATE_MATCH" ) : PartyUp_CurrentServer()
	if ( server != PARTY_PRIVATE_MATCH )
		server = PartyUp_ShownServer( server )

	array<string> others = []
	int size = 1
	bool leader = true
	if ( st.inParty )
	{
		array members = expect array( st.members )
		size = expect int( st.peopleCount )
		leader = st.leader == true
		foreach ( i, name in members )
		{
			if ( i != PartyUp_MyIndex( st ) && !GetConVarBool( "party_streamer" ) )
				others.append( PartyUp_ShownMember( st, i ) )
		}
		foreach ( entry in expect array( st.couchList ) )
		{
			table guest = expect table( entry )
			if ( guest.member != PartyUp_MyIndex( st ) && !GetConVarBool( "party_streamer" ) )
				others.append( expect string( guest.shown ) )
		}
	}
	int notReady = expect array( st.notReady ).len()

	string now = where + "\n" + server + "\n" + size + leader + notReady + st.hostMode + "\n" + file.ask + file.step + file.why
	foreach ( name in others )
		now += "\n" + name
	if ( now == file.written )
		return
	file.written = now

	table state = {}
	state[ "where" ] <- where
	state[ "server" ] <- server
	state[ "own" ] <- PartyUp_InOwnMatch()
	state[ "hosting" ] <- st.hostMode != ""
	state[ "party" ] <- size
	state[ "with" ] <- [] // an array of strings can't go in as it is
	array names = expect array( state[ "with" ] )
	foreach ( name in others )
		names.append( name )
	state[ "leader" ] <- leader
	state[ "notReady" ] <- notReady
	state[ "ask" ] <- file.ask
	state[ "step" ] <- file.step
	state[ "why" ] <- file.why
	state[ "joining" ] <- file.shown
	NSSaveJSONFile( STATE_FILE, state )
}
