// Joins the server picked in the PartyUp Manager's Servers tab.
//
// The manager writes join.json into this mod's save folder and starts the game. This reads it
// once at the main menu, deletes it, goes to the lobby the way Launch Northstar does, and joins
// the server the way the server browser does. The manager already matched the mods, and takes
// back a request the game hasn't picked up after a few minutes.

global function ManagerJoin_Init

const string JOIN_FILE = "join.json"

struct
{
	string id = ""
	string name = ""
	string password = ""
	bool cancelled = false
} file

void function ManagerJoin_Init()
{
	if ( !NSDoesFileExist( JOIN_FILE ) )
		return
	NSLoadJSONFile( JOIN_FILE, ManagerJoin_OnRequest, ManagerJoin_OnNoRequest )
}

void function ManagerJoin_OnNoRequest()
{
	NSDeleteFile( JOIN_FILE )
}

void function ManagerJoin_OnRequest( table request )
{
	// One try per request, so a crash or restart never joins on its own.
	NSDeleteFile( JOIN_FILE )
	if ( !( "id" in request ) || !( "name" in request ) || !( "password" in request ) )
		return
	file.id = expect string( request.id )
	file.name = expect string( request.name )
	file.password = expect string( request.password )
	thread ManagerJoin_Think()
}

void function ManagerJoin_Think()
{
	printt( "[PartyUp Manager] Joining " + file.name )

	// The same things the main menu's Launch Northstar button waits for. Up to three minutes, in
	// case Northstar's first-start question is open.
	int tries = 0
	while ( !ManagerJoin_SignedIn() )
	{
		tries++
		if ( tries > 1800 )
			return
		wait 0.1
	}

	// To the lobby first, unless you pressed Launch Northstar yourself.
	if ( !IsConnected() )
	{
		SetConVarString( "communities_hostname", "" )
		NSTryAuthWithLocalServer()
		while ( NSIsAuthenticatingWithServer() )
			WaitFrame()
		if ( !NSWasAuthSuccessful() )
		{
			ManagerJoin_Failed( NSGetAuthFailReason() )
			return
		}
		NSCompleteAuthWithLocalServer()
		if ( GetConVarString( "mp_gamemode" ) == "solo" )
			SetConVarString( "mp_gamemode", "tdm" )
		CloseAllDialogs()
		ClientCommand( "setplaylist tdm" )
		ClientCommand( "map mp_lobby" )
	}
	tries = 0
	while ( !( IsFullyConnected() && IsLobby() ) )
	{
		tries++
		if ( tries > 1800 )
			return
		wait 0.1
	}
	wait 1.5

	DialogData dialogData
	dialogData.showSpinner = true
	dialogData.header = "#CONNECTING"
	dialogData.message = "Joining " + file.name
	AddDialogButton( dialogData, "#CANCEL", ManagerJoin_Cancel )
	AddDialogFooter( dialogData, "#A_BUTTON_SELECT" )
	OpenDialog( dialogData )

	NSRequestServerList()
	tries = 0
	while ( NSIsRequestingServerList() && tries < 150 )
	{
		tries++
		wait 0.1
	}
	if ( file.cancelled )
		return
	if ( !NSMasterServerConnectionSuccessful() )
	{
		ManagerJoin_Failed( "Couldn't reach the Northstar server list." )
		return
	}

	ServerInfo target
	bool found = false
	foreach ( ServerInfo server in NSGetGameServers() )
	{
		if ( server.id == file.id )
		{
			target = server
			found = true
			break
		}
	}
	if ( !found )
	{
		ManagerJoin_Failed( file.name + " isn't in the server list any more." )
		return
	}
	if ( target.playerCount >= target.maxPlayerCount )
	{
		ManagerJoin_Failed( file.name + " is full now." )
		return
	}
	string missing = ManagerJoin_MissingMod( target )
	if ( missing != "" )
	{
		ManagerJoin_Failed( file.name + " needs " + missing + ", which isn't on. Refresh the Servers tab in the PartyUp Manager and join again." )
		return
	}

	NSTryAuthWithServer( target.index, file.password )
	file.password = ""
	while ( NSIsAuthenticatingWithServer() )
		WaitFrame()
	if ( file.cancelled )
		return
	if ( !NSWasAuthSuccessful() )
	{
		ManagerJoin_Failed( NSGetAuthFailReason() )
		return
	}
	CloseAllDialogs()
	NSConnectToAuthedServer()
}

bool function ManagerJoin_SignedIn()
{
	if ( GetConVarBool( "ns_auth_allow_insecure" ) )
		return true
	return NSIsMasterServerAuthenticated() && IsStryderAuthenticated()
}

// The first mod the server needs that isn't on in the right version. Northstar's own can differ.
string function ManagerJoin_MissingMod( ServerInfo server )
{
	foreach ( RequiredModInfo mod in server.requiredMods )
	{
		if ( mod.name.find( "Northstar." ) == 0 )
			continue
		bool have = false
		foreach ( ModInfo info in NSGetModInformation( mod.name ) )
		{
			if ( info.enabled && info.version == mod.version )
				have = true
		}
		if ( !have )
			return mod.name + " " + mod.version
	}
	return ""
}

void function ManagerJoin_Cancel()
{
	file.cancelled = true
}

void function ManagerJoin_Failed( string reason )
{
	printt( "[PartyUp Manager] Couldn't join: " + reason )
	CloseAllDialogs()

	DialogData dialogData
	dialogData.image = $"ui/menu/common/dialog_error"
	dialogData.header = "#ERROR"
	dialogData.message = reason
	AddDialogButton( dialogData, "#DISMISS" )
	AddDialogFooter( dialogData, "#A_BUTTON_SELECT" )
	AddDialogFooter( dialogData, "#B_BUTTON_DISMISS_RUI" )
	OpenDialog( dialogData )
}
