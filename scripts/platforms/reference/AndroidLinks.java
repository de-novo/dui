// Read only @attr cross-references. The SDK source archive is never executed,
// compiled or turned into a class path. Syntax comes from the JDK parser.
import com.sun.source.doctree.DocCommentTree;
import com.sun.source.doctree.UnknownBlockTagTree;
import com.sun.source.tree.ClassTree;
import com.sun.source.tree.CompilationUnitTree;
import com.sun.source.tree.MethodTree;
import com.sun.source.tree.VariableTree;
import com.sun.source.util.DocTrees;
import com.sun.source.util.JavacTask;
import com.sun.source.util.TreePathScanner;
import java.io.IOException;
import java.net.URI;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.List;
import java.util.regex.Pattern;
import java.util.stream.Collectors;
import java.util.zip.ZipFile;
import javax.tools.Diagnostic;
import javax.tools.JavaFileObject;
import javax.tools.SimpleJavaFileObject;
import javax.tools.ToolProvider;

class AndroidLinks extends TreePathScanner<Void, Void> {
    private static final Pattern TAG = Pattern.compile(
        "\\bref\\s+(?:android\\.)?R\\.styleable#([A-Za-z0-9_]+)\\b");
    private final DocTrees docs;
    private final CompilationUnitTree unit;
    private final ArrayDeque<String> names = new ArrayDeque<>();

    AndroidLinks(DocTrees docs, CompilationUnitTree unit) {
        this.docs = docs;
        this.unit = unit;
    }

    @Override public Void visitClass(ClassTree tree, Void p) {
        names.addLast(tree.getSimpleName().toString());
        attributes("type", "", List.of());
        super.visitClass(tree, p);
        names.removeLast();
        return null;
    }

    @Override public Void visitMethod(MethodTree tree, Void p) {
        var parameters = tree.getParameters().stream().map(v -> v.getType().toString()).toList();
        attributes("method", tree.getName().toString(), parameters);
        // Don't visit bodies, local types or anonymous implementations.
        return null;
    }

    @Override public Void visitVariable(VariableTree tree, Void p) {
        attributes("field", tree.getName().toString(), List.of());
        return null;
    }

    private void attributes(String kind, String name, List<String> parameters) {
        DocCommentTree comment = docs.getDocCommentTree(getCurrentPath());
        if (comment == null || names.isEmpty()) return;
        String owner = unit.getPackageName() + "." + String.join("$", names);
        for (var block : comment.getBlockTags()) {
            if (!(block instanceof UnknownBlockTagTree tag) || !tag.getTagName().equals("attr")) continue;
            var matcher = TAG.matcher(tag.getContent().stream()
                .map(Object::toString).collect(Collectors.joining(" ")));
            long pos = docs.getSourcePositions().getStartPosition(unit, comment, tag);
            long line = unit.getLineMap().getLineNumber(pos);
            String types = String.join("|", parameters).replaceAll("\\s+", " ");
            String reference = matcher.find() ? matcher.group(1) : "";
            System.out.println(String.join("\t", unit.getSourceFile().getName().substring(1),
                String.valueOf(line), kind, owner, name, types, reference));
        }
    }

    public static void main(String[] args) throws IOException {
        var compiler = ToolProvider.getSystemJavaCompiler();
        var pending = new ArrayList<JavaFileObject>();
        try (var archive = new ZipFile(Path.of(args[0]).toFile())) {
            for (var entry : archive.stream().filter(e -> e.getName().startsWith("src/android/"))
                    .filter(e -> e.getName().endsWith(".java")).toList()) {
                String text;
                try (var input = archive.getInputStream(entry)) {
                    text = new String(input.readAllBytes(), StandardCharsets.UTF_8);
                }
                if (!text.contains("@attr")) continue;
                URI uri = URI.create("string:///" + entry.getName());
                pending.add(new SimpleJavaFileObject(uri, JavaFileObject.Kind.SOURCE) {
                    @Override public CharSequence getCharContent(boolean ignore) {return text;}
                });
                if (pending.size() == 12) {
                    parse(compiler, pending);
                    pending.clear();
                }
            }
        }
        if (!pending.isEmpty()) parse(compiler, pending);
    }

    static void parse(javax.tools.JavaCompiler compiler, List<JavaFileObject> files) throws IOException {
        try (var manager = compiler.getStandardFileManager(null, null, StandardCharsets.UTF_8)) {
            var task = (JavacTask) compiler.getTask(null, manager, diagnostic -> {
                if (diagnostic.getKind() == Diagnostic.Kind.ERROR)
                    throw new IllegalArgumentException(diagnostic.getCode()+" "+diagnostic.getSource()+
                                                       " line "+diagnostic.getLineNumber());
            }, List.of("-proc:none", "-encoding", "UTF-8"), null, files);
            var docs = DocTrees.instance(task);
            for (var unit : task.parse()) new AndroidLinks(docs, unit).scan(unit, null);
        }
    }
}
