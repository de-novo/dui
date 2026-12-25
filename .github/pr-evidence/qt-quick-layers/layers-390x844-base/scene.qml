import QtQuick
Rectangle { objectName: "root"; color: "#fafbfd"
width: 390
height: 844
Rectangle { objectName: "root.0"; color: "#e4eef7"
x: 6
y: 6
width: 183
height: 199
Rectangle { objectName: "root.0.0"; color: "#e45d46"
x: 32
y: 24
width: 36
height: 20
transform: [Scale { origin.x: 8; origin.y: 4; xScale: 2; yScale: 1 }, Rotation { angle: 90 }, Translate { x: 32; y: 12 }]
}
}
Rectangle { objectName: "root.1"; color: "#e4eef7"
x: 201
y: 6
width: 183
height: 199
Rectangle { objectName: "root.1.0"; color: "#173855"
x: 16
y: 8
width: 119
height: 175
opacity: 0.5
Rectangle { objectName: "root.1.0.0"; color: "#ffb44a"
x: 24
y: 12
width: 119
height: 175
}
}
}
Rectangle { objectName: "root.2"; color: "#e4eef7"
x: 6
y: 217
width: 183
height: 199
Rectangle { objectName: "root.2.0"; color: "#173855"
x: 16
y: 8
width: 119
height: 175
opacity: 0.5
clip: true
Rectangle { objectName: "root.2.0.0"; color: "#ffb44a"
x: 24
y: 12
width: 119
height: 175
}
}
}
Rectangle { objectName: "root.3"; color: "#e4eef7"
x: 201
y: 217
width: 183
height: 199
Rectangle { objectName: "root.3.0"; color: "#173855"
x: 16
y: 8
width: 119
height: 175
clip: false
layer.enabled: true
Rectangle { objectName: "root.3.0.0"; color: "#ffb44a"
x: 24
y: 12
width: 119
height: 175
}
}
}
Rectangle { objectName: "root.4"; color: "#e4eef7"
x: 6
y: 428
width: 183
height: 199
Rectangle { objectName: "root.4.0"; color: "#173855"
x: 16
y: 8
width: 119
height: 175
opacity: 0.5
layer.enabled: true
Rectangle { objectName: "root.4.0.0"; color: "#ffb44a"
x: 24
y: 12
width: 119
height: 175
opacity: 0.5
}
}
}
Rectangle { objectName: "root.5"; color: "#e4eef7"
rotation: 180
x: 201
y: 428
width: 183
height: 199
Rectangle { objectName: "root.5.0"; color: "#173855"
x: 16
y: 8
width: 119
height: 175
opacity: 0.5
clip: true
layer.enabled: true
Rectangle { objectName: "root.5.0.0"; color: "#ffb44a"
x: 24
y: 12
width: 119
height: 175
}
}
}
Rectangle { objectName: "root.6"; color: "#e4eef7"
x: 6
y: 639
width: 183
height: 199
Rectangle { objectName: "root.6.0"; color: "#173855"
x: 16
y: 8
width: 119
height: 175
layer.enabled: true
opacity: 0.5
Rectangle { objectName: "root.6.0.0"; color: "#ffb44a"
x: 24
y: 12
width: 119
height: 175
}
}
}
Rectangle { objectName: "root.7"; color: "#e4eef7"
opacity: 0.5
x: 201
y: 639
width: 183
height: 199
Rectangle { objectName: "root.7.0"; color: "#173855"
x: 16
y: 8
width: 119
height: 175
opacity: 0.5
layer.enabled: true
Rectangle { objectName: "root.7.0.0"; color: "#ffb44a"
x: 24
y: 12
width: 119
height: 175
}
}
}
}
