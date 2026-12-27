import QtQuick

// Reads nothing. `loaded` says whether the file is there, which it is for a test that sets it.
QtObject {
  property string path
  property bool printErrors: true
  property bool loaded: false
}
