plugins {
    kotlin("jvm") version "2.1.0"
}

repositories {
    mavenCentral()
}

dependencies {
    implementation(kotlin("stdlib"))
    testImplementation(kotlin("test"))
    testImplementation("org.junit.jupiter:junit-jupiter:5.11.4")
}

tasks.test {
    useJUnitPlatform()
    systemProperty("java.library.path", "${rootProject.projectDir}/../../target/release")
}

sourceSets {
    main {
        kotlin.srcDir("src")
        java.srcDir("${rootProject.projectDir}/../java/java")
    }
    test {
        kotlin.srcDir("tests")
    }
}
