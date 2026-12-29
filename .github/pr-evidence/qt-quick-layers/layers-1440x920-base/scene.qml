import QtQuick
Rectangle { objectName: "root"; color: "#fafbfd"
width: 1440
height: 920
Rectangle { objectName: "root.0"; color: "#e4eef7"
x: 6
y: 6
width: 348
height: 448
Rectangle { objectName: "root.0.0"; color: "#e45d46"
x: 32
y: 24
width: 36
height: 20
transform: [Scale { origin.x: 8; origin.y: 4; xScale: 2; yScale: 1 }, Rotation { angle: 90 }, Translate { x: 32; y: 12 }]
}
}
Rectangle { objectName: "root.1"; color: "#e4eef7"
x: 366
y: 6
width: 348
height: 448
Rectangle { objectName: "root.1.0"; color: "#173855"
x: 16
y: 8
width: 284
height: 424
opacity: 0.5
Rectangle { objectName: "root.1.0.0"; color: "#ffb44a"
x: 24
y: 12
width: 284
height: 424
}
}
}
Rectangle { objectName: "root.2"; color: "#e4eef7"
x: 726
y: 6
width: 348
height: 448
Rectangle { objectName: "root.2.0"; color: "#173855"
x: 16
y: 8
width: 284
height: 424
opacity: 0.5
clip: true
Rectangle { objectName: "root.2.0.0"; color: "#ffb44a"
x: 24
y: 12
width: 284
height: 424
}
}
}
Rectangle { objectName: "root.3"; color: "#e4eef7"
x: 1086
y: 6
width: 348
height: 448
Rectangle { objectName: "root.3.0"; color: "#173855"
x: 16
y: 8
width: 284
height: 424
clip: false
layer.enabled: true
Rectangle { objectName: "root.3.0.0"; color: "#ffb44a"
x: 24
y: 12
width: 284
height: 424
}
}
}
Rectangle { objectName: "root.4"; color: "#e4eef7"
x: 6
y: 466
width: 348
height: 448
Rectangle { objectName: "root.4.0"; color: "#173855"
x: 16
y: 8
width: 284
height: 424
opacity: 0.5
layer.enabled: true
Rectangle { objectName: "root.4.0.0"; color: "#ffb44a"
x: 24
y: 12
width: 284
height: 424
opacity: 0.5
}
}
}
Rectangle { objectName: "root.5"; color: "#e4eef7"
rotation: 180
x: 366
y: 466
width: 348
height: 448
Rectangle { objectName: "root.5.0"; color: "#173855"
x: 16
y: 8
width: 284
height: 424
opacity: 0.5
clip: true
layer.enabled: true
Rectangle { objectName: "root.5.0.0"; color: "#ffb44a"
x: 24
y: 12
width: 284
height: 424
}
}
}
Rectangle { objectName: "root.6"; color: "#e4eef7"
x: 726
y: 466
width: 348
height: 448
Rectangle { objectName: "root.6.0"; color: "#173855"
x: 16
y: 8
width: 284
height: 424
layer.enabled: true
opacity: 0.5
Rectangle { objectName: "root.6.0.0"; color: "#ffb44a"
x: 24
y: 12
width: 284
height: 424
}
}
}
Rectangle { objectName: "root.7"; color: "#e4eef7"
opacity: 0.5
x: 1086
y: 466
width: 348
height: 448
Rectangle { objectName: "root.7.0"; color: "#173855"
x: 16
y: 8
width: 284
height: 424
opacity: 0.5
layer.enabled: true
Rectangle { objectName: "root.7.0.0"; color: "#ffb44a"
x: 24
y: 12
width: 284
height: 424
}
}
}
}
