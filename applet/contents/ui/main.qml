import QtQuick
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import org.kde.plasma.components as PlasmaComponents
import org.kde.plasma.core as PlasmaCore
import org.kde.plasma.extras as PlasmaExtras
import org.kde.plasma.plasma5support as Plasma5Support
import org.kde.plasma.plasmoid

PlasmoidItem {
    id: root

    property var notes: []
    property var labels: []
    property int open: 0
    property string error: ""
    property string today: Qt.formatDate(new Date(), "yyyy-MM-dd")

    // plasmashell does not always have ~/.local/bin in its PATH.
    readonly property string path: "PATH=\"$HOME/.local/bin:$PATH\" "

    Plasmoid.icon: "dev.wiormiw.kw"
    toolTipMainText: "KW"
    toolTipSubText: error || (open === 0 ? i18n("No open tasks") : i18np("1 open task", "%1 open tasks", open))
    switchWidth: Kirigami.Units.gridUnit * 14
    switchHeight: Kirigami.Units.gridUnit * 12

    // A shell runs these commands. So text from the user goes in as hex, and an id must look like one.
    function hex(text) {
        return unescape(encodeURIComponent(text)).split("").map(c => c.charCodeAt(0).toString(16).padStart(2, "0")).join("");
    }
    function isId(id) {
        return /^[0-9a-f-]{36}$/.test(id);
    }
    function refresh() {
        today = Qt.formatDate(new Date(), "yyyy-MM-dd");
        runner.run("kw applet", out => {
            try {
                const data = JSON.parse(out);
                [notes, labels, open] = [data.notes, data.labels, data.open];
            } catch (e) {
                error = i18n("KW gave an answer that the applet cannot read. Install both again.");
            }
        });
    }
    function add(text, labelId, done) {
        if (text.trim())
            runner.run("kw add " + (isId(labelId) ? "--label " + labelId + " " : "") + "--hex " + hex(text), () => { done(); refresh(); });
    }
    function setDone(id, done) {
        if (isId(id))
            runner.run("kw " + (done ? "done " : "undone ") + id, () => later.restart());
    }
    function show(args) {
        runner.run("setsid -f kw-app " + args + " >/dev/null 2>&1", () => {});
        root.expanded = false;
    }
    function dueText(due) {
        const days = Math.round((Date.parse(due) - Date.parse(today)) / 86400000);
        if (days === 0) return i18n("Today");
        if (days === 1) return i18n("Tomorrow");
        if (days < 0) return i18np("1 day late", "%1 days late", -days);
        return new Date(due + "T12:00:00").toLocaleDateString(Qt.locale(), "d MMM");
    }

    onExpandedChanged: expanded => { if (expanded) refresh(); }
    Component.onCompleted: refresh()

    Timer { interval: 30000; running: true; repeat: true; onTriggered: root.refresh() }
    // The flower stays visible for a moment before the finished task leaves the list.
    Timer { id: later; interval: 600; onTriggered: root.refresh() }

    Plasma5Support.DataSource {
        id: runner
        engine: "executable"
        property var waiting: ({})
        property int count: 0

        function run(command, then) {
            // The number makes each source new. Plasma does not run a source again that is still connected.
            const source = root.path + command + " #" + (++count);
            waiting[source] = then;
            connectSource(source);
        }
        onNewData: (source, data) => {
            disconnectSource(source);
            const then = waiting[source];
            delete waiting[source];
            if (data["exit code"] === 0) {
                root.error = "";
                if (then) then(data["stdout"]);
            } else {
                root.error = data["exit code"] === 127 ? i18n("The kw command is missing. Run deploy/install.sh again.") : data["stderr"].trim();
            }
        }
    }

    compactRepresentation: MouseArea {
        hoverEnabled: true
        onClicked: root.expanded = !root.expanded
        Accessible.role: Accessible.Button
        Accessible.name: root.toolTipMainText + ", " + root.toolTipSubText
        Kirigami.Icon { anchors.fill: parent; source: Plasmoid.icon; active: parent.containsMouse }
        Rectangle {
            visible: root.open > 0
            anchors { right: parent.right; bottom: parent.bottom }
            height: Math.max(Kirigami.Units.iconSizes.small * 0.8, number.implicitHeight)
            width: Math.max(height, number.implicitWidth + 6)
            radius: height / 2
            color: "#6bc618"
            PlasmaComponents.Label { id: number; anchors.centerIn: parent; text: root.open > 99 ? "99+" : root.open; color: "#10220a"; font.pixelSize: Kirigami.Units.iconSizes.small * 0.6; font.weight: Font.DemiBold }
        }
    }

    fullRepresentation: PlasmaExtras.Representation {
        Layout.preferredWidth: Kirigami.Units.gridUnit * 20
        Layout.preferredHeight: Kirigami.Units.gridUnit * 24
        Layout.minimumWidth: Kirigami.Units.gridUnit * 14
        Layout.minimumHeight: Kirigami.Units.gridUnit * 12
        collapseMarginsHint: true

        header: PlasmaExtras.PlasmoidHeading {
            ColumnLayout {
                anchors.fill: parent
                spacing: Kirigami.Units.smallSpacing
                RowLayout {
                    Layout.fillWidth: true
                    PlasmaExtras.Heading { Layout.fillWidth: true; level: 3; text: root.open === 0 ? i18n("No open tasks") : i18np("1 open task", "%1 open tasks", root.open) }
                    PlasmaComponents.ToolButton { text: i18n("Open KW"); onClicked: root.show("") }
                }
                RowLayout {
                    Layout.fillWidth: true
                    PlasmaComponents.TextField {
                        id: field
                        Layout.fillWidth: true
                        placeholderText: i18n("Write a note, then Enter")
                        // The text only goes away after KW saved it.
                        onAccepted: root.add(text, label.currentValue ?? "", () => field.clear())
                        Connections { target: root; function onExpandedChanged() { if (root.expanded) field.forceActiveFocus(); } }
                    }
                    PlasmaComponents.ComboBox {
                        id: label
                        Layout.preferredWidth: Kirigami.Units.gridUnit * 7
                        textRole: "name"
                        valueRole: "id"
                        Accessible.name: i18n("Label")
                        property bool chosen: false
                        property string keep: ""
                        onActivated: { chosen = true; keep = currentValue; }
                        // A refresh makes a new list. The choice stays. At the start it is the first label with tick boxes.
                        model: root.labels
                        onModelChanged: {
                            const i = root.labels.findIndex(l => chosen ? l.id === keep : l.checkable);
                            currentIndex = Math.max(0, i);
                        }
                    }
                }
                PlasmaComponents.Label { Layout.fillWidth: true; visible: root.error; text: root.error; wrapMode: Text.Wrap; color: Kirigami.Theme.negativeTextColor }
            }
        }

        PlasmaComponents.ScrollView {
            anchors.fill: parent
            ListView {
                id: list
                model: root.notes
                clip: true
                PlasmaExtras.PlaceholderMessage {
                    anchors.centerIn: parent
                    width: parent.width - Kirigami.Units.gridUnit * 4
                    visible: list.count === 0 && !root.error
                    text: i18n("Nothing to do")
                    explanation: i18n("Tasks and goals that are not finished show up here")
                }
                delegate: PlasmaComponents.ItemDelegate {
                    id: row
                    required property var modelData
                    property bool done: false
                    readonly property string name: modelData.title || modelData.excerpt.trim().split("\n")[0]
                    width: ListView.view.width
                    onClicked: if (root.isId(modelData.id)) root.show("--note " + modelData.id)
                    Accessible.name: name
                    contentItem: RowLayout {
                        spacing: Kirigami.Units.smallSpacing * 2
                        PlasmaComponents.ToolButton {
                            Layout.alignment: Qt.AlignTop
                            checkable: true
                            checked: row.done
                            Accessible.role: Accessible.CheckBox
                            Accessible.name: i18n("%1: done", row.name)
                            onClicked: { row.done = !row.done; root.setDone(row.modelData.id, row.done); }
                            background: null
                            contentItem: Image { source: Qt.resolvedUrl(row.done ? "../images/bloom.svg" : "../images/bud.svg"); sourceSize: Qt.size(Kirigami.Units.iconSizes.smallMedium, Kirigami.Units.iconSizes.smallMedium); fillMode: Image.PreserveAspectFit }
                        }
                        ColumnLayout {
                            spacing: 0
                            PlasmaComponents.Label { Layout.fillWidth: true; text: row.name; textFormat: Text.PlainText; elide: Text.ElideRight; font.strikeout: row.done }
                            PlasmaComponents.Label {
                                visible: !!row.modelData.due
                                text: row.modelData.due ? root.dueText(row.modelData.due) : ""
                                font: Kirigami.Theme.smallFont
                                color: row.modelData.due && row.modelData.due < root.today ? Kirigami.Theme.negativeTextColor : Kirigami.Theme.disabledTextColor
                            }
                        }
                    }
                }
            }
        }
    }
}
