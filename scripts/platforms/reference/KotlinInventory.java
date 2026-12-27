// Read Kotlin declarations with the compiler's metadata reader. The SDK jars
// are data inputs. They are never put on the class path or loaded as classes.
import java.io.ByteArrayInputStream;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.StringJoiner;
import java.util.zip.ZipInputStream;

import org.jetbrains.kotlin.metadata.ProtoBuf;
import org.jetbrains.kotlin.metadata.deserialization.Flags;
import org.jetbrains.kotlin.metadata.deserialization.NameResolver;
import org.jetbrains.kotlin.metadata.deserialization.ProtoTypeTableUtilKt;
import org.jetbrains.kotlin.metadata.deserialization.TypeTable;
import org.jetbrains.kotlin.metadata.jvm.JvmProtoBuf;
import org.jetbrains.kotlin.metadata.jvm.deserialization.JvmMemberSignature;
import org.jetbrains.kotlin.metadata.jvm.deserialization.JvmProtoBufUtil;
import org.jetbrains.org.objectweb.asm.ClassReader;
import org.jetbrains.org.objectweb.asm.Opcodes;
import org.jetbrains.org.objectweb.asm.tree.AnnotationNode;
import org.jetbrains.org.objectweb.asm.tree.ClassNode;

public final class KotlinInventory {
    private final String owner;
    private final String ownerAccess;
    private final NameResolver names;
    private final TypeTable types;

    private KotlinInventory(String owner, String access, NameResolver names, ProtoBuf.TypeTable table) {
        this.owner = owner;
        this.ownerAccess = access;
        this.names = names;
        this.types = new TypeTable(table);
    }

    private String type(ProtoBuf.Type type) {
        if (type == null) return "";
        String base;
        if (type.hasClassName()) base = names.getQualifiedClassName(type.getClassName());
        else if (type.hasTypeAliasName()) base = names.getQualifiedClassName(type.getTypeAliasName());
        else if (type.hasTypeParameterName()) base = names.getString(type.getTypeParameterName());
        else if (type.hasTypeParameter()) base = "#" + type.getTypeParameter();
        else base = "?";
        var values = new StringJoiner(",", "<", ">").setEmptyValue("");
        for (var part : type.getArgumentList()) {
            var detail = ProtoTypeTableUtilKt.type(part, types);
            values.add(part.getProjection().name() + ":" + type(detail));
        }
        return base.replace('/', '.') + values + (type.getNullable() ? "?" : "");
    }

    private static String access(int flags) {
        return Flags.VISIBILITY.get(flags).name();
    }

    private void report(String role, String name, int flags, String signature, String receiver,
                        String result, List<ProtoBuf.ValueParameter> arguments) {
        var fields = new StringJoiner("\t");
        fields.add(owner).add(ownerAccess).add(role).add(name).add(access(flags))
            .add(signature).add(receiver).add(result);
        for (var arg : arguments) {
            fields.add(names.getString(arg.getName()))
                .add(type(ProtoTypeTableUtilKt.type(arg, types)))
                .add(Flags.DECLARES_DEFAULT_VALUE.get(arg.getFlags()) ? "optional" : "required");
        }
        System.out.println(fields);
    }

    private static String descriptor(JvmMemberSignature.Method method) {
        return method == null ? "" : method.getName() + ":" + method.getDesc();
    }

    private void members(List<ProtoBuf.Function> functions, List<ProtoBuf.Property> properties) {
        for (var function : functions) {
            var sig = JvmProtoBufUtil.INSTANCE.getJvmMethodSignature(function, names, types);
            report("function", names.getString(function.getName()), function.getFlags(), descriptor(sig),
                type(ProtoTypeTableUtilKt.receiverType(function, types)),
                type(ProtoTypeTableUtilKt.returnType(function, types)), function.getValueParameterList());
        }
        for (var prop : properties) {
            String getter = "";
            if (prop.hasExtension(JvmProtoBuf.propertySignature)) {
                var sig = prop.getExtension(JvmProtoBuf.propertySignature);
                if (sig.hasGetter() && sig.getGetter().hasName() && sig.getGetter().hasDesc()) {
                    getter = names.getString(sig.getGetter().getName()) + ":" +
                        names.getString(sig.getGetter().getDesc());
                }
            }
            report(Flags.IS_VAR.get(prop.getFlags()) ? "var" : "val", names.getString(prop.getName()),
                prop.getFlags(), getter, type(ProtoTypeTableUtilKt.receiverType(prop, types)),
                type(ProtoTypeTableUtilKt.returnType(prop, types)), List.of());
        }
    }

    private static String[] strings(Object value) {
        return ((List<?>)value).toArray(String[]::new);
    }

    // Keep JVM visibility and synthetic markers separate from Kotlin source
    // visibility. A public bridge is not another public Kotlin declaration.
    private static void abi(String owner, String name, String descriptor, int flags, boolean method) {
        if ((flags & Opcodes.ACC_PUBLIC) == 0) return;
        System.out.println(String.join("\t", "abi", owner, name + ":" + descriptor,
            (flags & Opcodes.ACC_SYNTHETIC) != 0 ? "synthetic" : "",
            method && (flags & Opcodes.ACC_BRIDGE) != 0 ? "bridge" : "",
            !method && (flags & Opcodes.ACC_ENUM) != 0 ? "enum" : ""));
    }

    private static void read(byte[] bytes) {
        var node = new ClassNode();
        new ClassReader(bytes).accept(node, ClassReader.SKIP_CODE | ClassReader.SKIP_DEBUG | ClassReader.SKIP_FRAMES);
        String owner = node.name.replace('/', '.');
        if ((node.access & Opcodes.ACC_PUBLIC) != 0) {
            for (var method : node.methods) abi(owner, method.name, method.desc, method.access, true);
            for (var field : node.fields) abi(owner, field.name, field.desc, field.access, false);
        }
        if (node.visibleAnnotations == null) return;
        for (AnnotationNode annotation : node.visibleAnnotations) {
            if (!annotation.desc.equals("Lkotlin/Metadata;")) continue;
            int kind = 1;
            String[] data = {}, strings = {};
            for (int i = 0; i < annotation.values.size(); i += 2) {
                Object value = annotation.values.get(i + 1);
                switch ((String)annotation.values.get(i)) {
                    case "k" -> kind = (int)value;
                    case "d1" -> data = strings(value);
                    case "d2" -> strings = strings(value);
                }
            }
            if (kind == 2 || kind == 4 || kind == 5) {
                System.out.println("facade\t" + owner + "\t" + kind);
            }
            if (data.length == 0) continue;
            if (kind == 1) {
                var pair = JvmProtoBufUtil.readClassDataFrom(data, strings);
                var info = pair.getSecond();
                boolean local = pair.getFirst().isLocalClassName(info.getFqName());
                var sdk = new KotlinInventory(owner, local ? "LOCAL" : access(info.getFlags()),
                    pair.getFirst(), info.getTypeTable());
                String typeName = sdk.names.getQualifiedClassName(info.getFqName()).replace('/', '.');
                System.out.println(String.join("\t", "class", owner, sdk.ownerAccess, typeName,
                    Flags.CLASS_KIND.get(info.getFlags()).name()));
                sdk.members(info.getFunctionList(), info.getPropertyList());
                for (var ctor : info.getConstructorList()) {
                    var id = JvmProtoBufUtil.INSTANCE.getJvmConstructorSignature(ctor, sdk.names, sdk.types);
                    sdk.report("constructor", "<init>", ctor.getFlags(), descriptor(id), "", owner,
                        ctor.getValueParameterList());
                }
            } else if (kind == 2 || kind == 5) {
                var pair = JvmProtoBufUtil.readPackageDataFrom(data, strings);
                var info = pair.getSecond();
                var sdk = new KotlinInventory(owner, "PACKAGE", pair.getFirst(), info.getTypeTable());
                sdk.members(info.getFunctionList(), info.getPropertyList());
            }
        }
    }

    private static void inspect(byte[] jar) throws IOException {
        try (var stream = new ZipInputStream(new ByteArrayInputStream(jar))) {
            for (var entry = stream.getNextEntry(); entry != null; entry = stream.getNextEntry()) {
                String name = entry.getName();
                if (name.startsWith("androidx/compose/") && name.endsWith(".class")) read(stream.readAllBytes());
            }
        }
    }

    public static void main(String[] archives) throws IOException {
        for (String archive : archives) {
            System.out.println("archive\t" + Path.of(archive).getFileName());
            try (var stream = new ZipInputStream(Files.newInputStream(Path.of(archive)))) {
                for (var entry = stream.getNextEntry(); entry != null; entry = stream.getNextEntry()) {
                    if (entry.getName().equals("classes.jar")) inspect(stream.readAllBytes());
                }
            }
        }
    }
}
